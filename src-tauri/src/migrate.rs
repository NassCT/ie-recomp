//! Taking over an old installation (decision 0005). Inventory first, then an explicit
//! confirmation of precisely that inventory. Neither the old installation nor an existing
//! entry in the new one is changed. A different save of the same name comes beside, under the next
//! free number; the other incompatible/conflicting entries stay in the old folder.

use crate::{
    cartridge::{self, Version}, error::fail, game, game_settings, migration_copy as copy,
    mods, paths::Paths, saves, saves_3ds,
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub saves: usize,
    pub mods: usize,
    pub shots: usize,
    pub settings: bool,
    pub settings_count: usize,
    pub backups: usize,
    pub states: usize,
    pub duplicates: usize,
    pub conflicts: usize,
    pub skipped: usize,
    pub failed: usize,
    pub bytes: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Inventory {
    pub report: Report,
    pub token: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
enum Kind { Save, Mod, Shot, Settings, Backup, State }

impl Report {
    fn add(&mut self, kind: Kind, bytes: u64) {
        match kind {
            Kind::Save => self.saves += 1,
            Kind::Mod => self.mods += 1,
            Kind::Shot => self.shots += 1,
            Kind::Settings => { self.settings = true; self.settings_count += 1; }
            Kind::Backup => self.backups += 1,
            Kind::State => self.states += 1,
        }
        self.bytes = self.bytes.saturating_add(bytes);
    }
}

#[derive(Debug)]
struct File {
    source: PathBuf,
    target: PathBuf,
    expected: copy::Fingerprint,
    replacement: Option<Vec<u8>>,
}
impl File {
    fn read(source: &Path, target: &Path) -> Result<Self, String> {
        Ok(Self {
            source: source.into(), target: target.into(),
            expected: copy::fingerprint(source).map_err(|e| e.to_string())?,
            replacement: None,
        })
    }
    fn transformed(mut self, bytes: Vec<u8>) -> Self {
        self.replacement = Some(bytes);
        self
    }
    fn bytes(&self) -> u64 {
        self.replacement.as_ref().map_or(self.expected.bytes, |b| b.len() as u64)
    }
    fn matches_target(&self) -> bool {
        let Ok(found) = copy::fingerprint(&self.target) else { return false; };
        match &self.replacement {
            Some(data) => !found.directory && found.bytes == data.len() as u64 && found.sha == <[u8; 32]>::from(Sha256::digest(data)),
            None => found == self.expected,
        }
    }
    fn publish(&self) -> Result<(), String> {
        if self.matches_target() { return Ok(()); } // already verified (e.g. sidecar of a prior interrupted copy)
        if copy::fingerprint(&self.source).ok().as_ref() != Some(&self.expected) {
            return Err("The source changed after inventory".into());
        }
        match &self.replacement {
            Some(data) => copy::write_verified(&self.target, data),
            None => copy::copy_verified(&self.source, &self.target, &self.expected),
        }.map_err(|e| e.to_string())
    }
}

#[derive(Debug)]
struct Group {
    kind: Kind,
    files: Vec<File>, // sidecars first, then the entry that makes them visible
    required: Option<(PathBuf, copy::Fingerprint)>,
}
impl Group {
    fn bytes(&self) -> u64 { self.files.iter().map(File::bytes).sum() }
}

#[derive(Debug, Default)]
struct Plan {
    report: Report,
    groups: Vec<Group>,
    known: BTreeMap<Kind, BTreeSet<[u8; 32]>>,
    targets: BTreeSet<PathBuf>,
}

fn present(path: &Path) -> bool { path.symlink_metadata().is_ok() }

fn children(dir: &Path) -> Vec<PathBuf> {
    if copy::checked_path(dir).is_err() { return Vec::new(); }
    let mut list: Vec<_> = fs::read_dir(dir).into_iter().flatten().filter_map(|e| e.ok().map(|e| e.path())).collect();
    list.sort();
    list
}

fn name(path: &Path) -> Option<&str> {
    let n = path.file_name()?.to_str()?;
    // The destination may be on Windows even when the source was elsewhere.
    (saves::valid_name(n) && !n.contains([':', '*', '?', '"', '<', '>', '|']) && !n.ends_with(['.', ' '])).then_some(n)
}

fn settings_files(dir: &Path, v: &Version) -> Vec<PathBuf> {
    let mut out = vec![game::ini_of(dir, v), dir.join(format!("{}.ini", v.old_stem))];
    if v.code == cartridge::versions()[0].code { out.push(dir.join("boej.ini")); }
    out
}

pub fn looks_like_install(dir: &Path) -> bool {
    dir.join("saves").is_dir() || cartridge::versions().iter().any(|v| settings_files(dir, v).iter().any(|p| p.is_file()))
}

fn logical_sha(kind: Kind, path: &Path) -> Option<[u8; 32]> {
    if kind == Kind::Save {
        if let Some(v) = path.file_name().and_then(|n| n.to_str()).and_then(saves_3ds::version_of_id) {
            let file = saves::find_ie3_save_file(path, v.code)?;
            return copy::fingerprint(&file).ok().map(|fp| fp.sha);
        }
    }
    copy::fingerprint(path).ok().map(|fp| fp.sha)
}

impl Plan {
    fn seed(&mut self, kind: Kind, paths: impl IntoIterator<Item = PathBuf>) {
        for p in paths {
            if let Some(sha) = logical_sha(kind, &p) {
                self.known.entry(kind).or_default().insert(sha);
            }
        }
    }
    /// Copy an entire logical object. An occupied but different target, including an orphaned
    /// sidecar, is deliberately left alone (a save has another name by then, `free_target`; the source and its associated metadata stay together).
    fn add(&mut self, kind: Kind, files: Vec<File>) -> bool {
        let Some(main) = files.last() else { return false; };
        if files.iter().any(|f| copy::checked_path(&f.target).is_err()) {
            self.report.conflicts += 1;
            return false;
        }
        // Deduplicate only logical entries in the same category, not primary saves vs safety copies.
        let sha = logical_sha(kind, &main.source).unwrap_or(main.expected.sha);
        if self.known.entry(kind).or_default().contains(&sha) && kind != Kind::Settings {
            self.report.duplicates += 1;
            return false;
        }
        if self.occupied(&files) {
            self.report.conflicts += 1;
            return false;
        }
        if files.iter().all(File::matches_target) {
            self.report.duplicates += 1;
            return false;
        }
        self.known.entry(kind).or_default().insert(sha);
        self.targets.extend(files.iter().map(|f| f.target.clone()));
        let group = Group { kind, files, required: None };
        self.report.add(kind, group.bytes());
        self.groups.push(group);
        true
    }
    /// Something else is, or will be, under one of these names.
    fn occupied(&self, files: &[File]) -> bool {
        files.iter().any(|f| self.targets.contains(&f.target) || (present(&f.target) && !f.matches_target()))
    }
    /// The same save is already there or already planned, whatever its name.
    fn knows(&self, kind: Kind, source: &Path) -> bool {
        logical_sha(kind, source).is_some_and(|sha| self.known.get(&kind).is_some_and(|k| k.contains(&sha)))
    }
    fn invalid(&mut self) { self.report.skipped += 1; }
    fn token(&self) -> String {
        // The token is an opaque local hash of actions and their source fingerprints, never a
        // saved file or a copy of a player's contents. Vectors are sorted deterministically.
        format!("{:x}", Sha256::digest(format!("{:?}|{:?}", self.report, self.groups).as_bytes()))
    }
}

fn one(from: &Path, to: &Path) -> Result<Vec<File>, String> { Ok(vec![File::read(from, to)?]) }

fn suffix(path: &Path, extension: &str) -> PathBuf { path.with_extension(extension) }

/// Keep metadata paired with its save; set the permanent imported mark even on the first import
/// (decision 0011). The old marks JSON is never rewritten.
pub(crate) const IMPORTED_SHA: &str = "importedSha";
fn hex(sha: &[u8; 32]) -> String { sha.iter().map(|b| format!("{b:02x}")).collect() }
fn save_group(source: &Path, target: &Path, is_3ds: bool) -> Result<Vec<File>, String> {
    let main = File::read(source, target)?;
    let mut out = Vec::new();
    let exts = if is_3ds { vec!["label.json", "origin.json", "achievements.json"] }
        else { vec!["label.json", "achievements.json"] };
    for ext in exts {
        let p = suffix(source, ext);
        if present(&p) { out.push(File::read(&p, &suffix(target, ext))?); }
    }
    let marks = saves::marks_of(source);
    let mut json = if present(&marks) {
        if copy::fingerprint(&marks).map_err(|e| e.to_string())?.bytes > 1_048_576 { return Err("marks too large".into()); }
        serde_json::from_slice::<serde_json::Map<String, serde_json::Value>>(&fs::read(&marks).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?
    } else { serde_json::Map::new() };
    json.insert("imported".into(), true.into());
    json.entry("modified").or_insert(false.into());
    // Played since, the save has other bytes: this is how a second import still knows it.
    if let Some(sha) = logical_sha(Kind::Save, source) { json.insert(IMPORTED_SHA.into(), hex(&sha).into()); }
    // If no original marks file, use the primary's source fingerprint to guard this derived value.
    let marks_source = if present(&marks) { &marks } else { source };
    out.push(File::read(marks_source, &saves::marks_of(target))?
        .transformed(serde_json::to_vec_pretty(&json).map_err(|e| e.to_string())?));
    out.push(main);
    Ok(out)
}

/// Another name for a save whose own is taken by a different one ("mark-1" → "mark-2",
/// "ie3ogre" → "ie3ogre-1"): the first number nothing uses, neither a save, nor what goes with
/// it, nor safety copies, nor another save of the old installation (`theirs`, in lowercase). What
/// an interrupted import left there of this same save is not in the way.
fn free_target(plan: &Plan, to: &Paths, src: &Path, id: &str, edition: Option<&Version>, theirs: &BTreeSet<String>) -> Result<(PathBuf, Vec<File>), String> {
    let stem = Path::new(id).file_stem().and_then(|s| s.to_str()).unwrap_or(id);
    let base = edition.map_or_else(|| saves::base_of(stem), |v| v.stem);
    for n in 1u32.. {
        let name = format!("{base}-{n}");
        let id = if edition.is_some() { name.clone() } else { format!("{name}.sav") };
        let target = to.saves().join(&id);
        if theirs.contains(&id.to_lowercase()) || present(&target) || present(&to.backups().join(&name)) { continue; }
        let group = save_group(src, &target, edition.is_some())?;
        let beside = ["label.json", "achievements.json", "marks.json", "origin.json", "iesave", "iesave.part"].map(|ext| suffix(&target, ext));
        if !plan.occupied(&group) && !beside.iter().chain([&saves::bak_of(&target)])
            .any(|p| present(p) && group.iter().all(|f| f.target != *p)) { return Ok((target, group)); }
    }
    Err("no free name".into())
}

/// What the save was when it was imported (`save_group`).
fn imported_sha(save: &Path) -> Option<[u8; 32]> {
    let marks = saves::marks_of(save);
    if copy::fingerprint(&marks).ok()?.bytes > 1_048_576 { return None; }
    let json: serde_json::Value = serde_json::from_slice(&fs::read(marks).ok()?).ok()?;
    let text = json.get(IMPORTED_SHA)?.as_str().filter(|t| t.len() == 64 && t.is_ascii())?;
    let mut sha = [0; 32];
    for (i, byte) in sha.iter_mut().enumerate() { *byte = u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).ok()?; }
    Some(sha)
}

fn valid_ds(path: &Path) -> bool {
    if copy::checked_path(path).is_err() || path.metadata().ok().map(|m| m.len()) != Some(saves::SAVE_SIZE as u64) { return false; }
    fs::read(path).is_ok_and(|data| {
        let s = saves::read(&data);
        s.valid && !s.empty && !s.unknown && saves::body_whole(&data)
            && cartridge::version_of_save(&s.code).is_some_and(|v| !v.is_3ds())
    })
}

fn save_entries(dir: &Path) -> Vec<PathBuf> {
    children(dir).into_iter().filter(|p| {
        p.extension().is_some_and(|e| e.eq_ignore_ascii_case("sav"))
        || p.file_name().and_then(|n| n.to_str()).and_then(saves_3ds::version_of_id).is_some()
    }).collect()
}

fn recognized_state(path: &Path) -> bool {
    use std::io::Read;
    if copy::checked_path(path).is_err() { return false; }
    let Ok(meta) = path.symlink_metadata() else { return false; };
    if !meta.is_file() || meta.len() < 48 { return false; }
    let mut magic = [0; 8];
    fs::File::open(path).and_then(|mut f| f.read_exact(&mut magic)).is_ok()
        && (&magic == b"IE3STATE" || (&magic == b"CTRSTATE" && meta.len() >= 56))
}

/// Old Windows installations may have ANSI or UTF-16 settings. Only recognized values
/// are imported; decoding never copies arbitrary unknown text from the source INI.
fn read_ini(path: &Path) -> Result<String, String> {
    copy::checked_path(path).map_err(|e| e.to_string())?;
    if path.metadata().map_err(|e| e.to_string())?.len() > 1_048_576 { return Err("settings file too large".into()); }
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    if bytes.starts_with(&[0xff, 0xfe]) || bytes.starts_with(&[0xfe, 0xff]) {
        let le = bytes[0] == 0xff;
        let mut words = bytes[2..].chunks_exact(2);
        let text: Vec<_> = words.by_ref().map(|b| if le { u16::from_le_bytes([b[0], b[1]]) }
            else { u16::from_be_bytes([b[0], b[1]]) }).collect();
        if !words.remainder().is_empty() { return Err("invalid UTF-16 settings".into()); }
        String::from_utf16(&text).map_err(|e| e.to_string())
    } else {
        Ok(match std::str::from_utf8(&bytes) {
            Ok(text) => text.trim_start_matches('\u{feff}').to_owned(),
            Err(_) => encoding_rs::WINDOWS_1252.decode_without_bom_handling(&bytes).0.into_owned(),
        })
    }
}

fn settings_text(old: &str, v: &Version) -> Vec<u8> {
    // Whitelist the launcher's recognized, validated settings. No old credentials, paths,
    // arbitrary game keys or enabled mods are copied, even if an old INI has repeated sections.
    let mut text = String::new();
    for (id, value) in game_settings::read_text_for(old, v.is_3ds()) {
        let Some((section, key)) = id.split_once('.') else { continue; };
        if section == "has" { continue; }
        if game::ini_get(old, section, key).is_some() ||
            ((section == "keyboard") && game::ini_get(old, "keyboard", "by_position").is_none()) ||
            (id == "video.layout" && game::ini_get(old, "video", "wide_layout").is_some()) {
            text = game::ini_set(&text, section, key, &value);
        }
    }
    text = game::ini_set(&text, "keyboard", "by_position", "true");
    game::ini_set(&text, "mods", "enabled", "").into_bytes()
}

fn listed_enabled(root: &Path) -> Result<BTreeSet<String>, String> {
    let mut out = BTreeSet::new();
    for v in cartridge::versions() {
        let Some(path) = settings_files(root, v).into_iter().find(|p| present(p)) else { continue; };
        let text = read_ini(&path)?;
        // A missing active mod is still active if its folder is copied later.
        let mut inside = false;
        for l in text.lines().map(|l| l.trim().trim_start_matches('\u{feff}')) {
            if l.starts_with('[') { inside = l.trim_matches(|c| c == '[' || c == ']').trim().eq_ignore_ascii_case("mods"); }
            else if inside && !l.starts_with(';') {
                if let Some((key, val)) = l.split_once('=') {
                    if key.trim().eq_ignore_ascii_case("enabled") {
                        out.extend(val.split(',').map(|n| n.trim().to_lowercase()));
                    }
                }
            }
        }
    }
    Ok(out)
}

fn append(plan: &mut Plan, kind: Kind, group: Result<Vec<File>, String>) -> bool {
    match group { Ok(files) => plan.add(kind, files), Err(_) => { plan.invalid(); false } }
}

fn plan(to: &Paths, from: &Path) -> Result<Plan, String> {
    if !looks_like_install(from) { return Err(fail("migrate.notAnInstall").into()); }
    copy::no_overlap(from, &[&to.data, &to.shots, &to.local]).map_err(|_| fail("migrate.sameFolder"))?;
    let mut plan = Plan::default();
    let dest_saves = to.saves();
    let old_saves = from.join("saves");
    plan.seed(Kind::Save, save_entries(&dest_saves));
    for sha in save_entries(&dest_saves).iter().filter_map(|p| imported_sha(p)) {
        plan.known.entry(Kind::Save).or_default().insert(sha);
    }
    let theirs: BTreeSet<_> = save_entries(&old_saves).iter().filter_map(|p| name(p)).map(str::to_lowercase).collect();
    // Backups only follow a save which we copied (under the name it has here), or an exact existing
    // primary at that name. Never merge safety copies of two different saves just because they share a filename.
    let mut backup_names = BTreeMap::new();
    for src in save_entries(&old_saves) {
        let Some(id) = name(&src) else { plan.invalid(); continue; };
        let mut dst = dest_saves.join(id);
        let edition = saves_3ds::version_of_id(id);
        let is_3ds = edition.is_some();
        let valid = if let Some(v) = edition {
            copy::fingerprint(&src).is_ok_and(|fp| fp.directory) && saves_3ds::holds_game(&src, v)
        } else { valid_ds(&src) };
        if !valid { plan.invalid(); continue; }
        let same_target = copy::fingerprint(&src).ok().zip(copy::fingerprint(&dst).ok()).is_some_and(|(a,b)| a == b);
        let mut group = save_group(&src, &dst, is_3ds);
        if !same_target && !plan.knows(Kind::Save, &src) && group.as_ref().is_ok_and(|files| plan.occupied(files)) {
            match free_target(&plan, to, &src, id, edition, &theirs) {
                Ok((target, files)) => { dst = target; group = Ok(files); }
                Err(e) => group = Err(e),
            }
        }
        // Already here whole under another name (an import cut before the safety copies).
        let elsewhere = (!same_target).then(|| copy::fingerprint(&src).ok()).flatten().and_then(|fp|
            save_entries(&dest_saves).into_iter().find(|p| imported_sha(p).is_some() && copy::fingerprint(p).is_ok_and(|other| other == fp)));
        let added = append(&mut plan, Kind::Save, group);
        let resumed = !added && elsewhere.is_some();
        if let Some(there) = elsewhere.filter(|_| resumed) { dst = there; }
        if added || same_target || resumed {
            // Its safety copies follow it, under its name here.
            let backup_of = |p: &Path| (if is_3ds { p.file_name() } else { p.file_stem() }).and_then(|n| n.to_str()).unwrap_or(id).to_string();
            if let Ok(fp) = copy::fingerprint(&src) {
                backup_names.insert(backup_of(&src), (backup_of(&dst), dst, fp));
            }
        }
    }

    let mods_src = from.join("mods");
    let mods_dst = to.data.join("mods");
    let existing: Vec<_> = children(&mods_dst).into_iter().filter(|p| name(p).is_some()).collect();
    plan.seed(Kind::Mod, existing.clone());
    let mut names = BTreeSet::new();
    let mut native_ids = BTreeSet::new();
    for path in existing {
        if copy::fingerprint(&path).is_ok() {
            if let Some((label, native)) = mods::migration_identity(&path) {
                names.insert(label);
                if let Some(id) = native { native_ids.insert(id); }
            }
        }
    }
    let enabled = listed_enabled(&to.data);
    for src in children(&mods_src) {
        let Some(id) = name(&src) else { continue; }; // hidden folders (including deleted mods) aren't active mods
        let Ok(fp) = copy::fingerprint(&src) else { plan.invalid(); continue; };
        if plan.known.entry(Kind::Mod).or_default().contains(&fp.sha) { plan.report.duplicates += 1; continue; }
        let Some((label, native)) = mods::migration_identity(&src) else { plan.invalid(); continue; };
        if enabled.as_ref().map_or(true, |ids| ids.contains(&id.to_lowercase()))
            || names.contains(&label) || native.as_ref().is_some_and(|n| native_ids.contains(n)) {
            plan.report.conflicts += 1;
            continue;
        }
        if append(&mut plan, Kind::Mod, one(&src, &mods_dst.join(id))) {
            names.insert(label);
            if let Some(id) = native { native_ids.insert(id); }
        }
    }

    let shots = from.join("screenshots");
    plan.seed(Kind::Shot, children(&to.shots).into_iter().filter(|p| p.extension().and_then(|e| e.to_str())
        .is_some_and(|e| matches!(e.to_lowercase().as_str(), "png" | "bmp"))));
    for src in children(&shots) {
        let Some(id) = name(&src) else { plan.invalid(); continue; };
        let image = src.extension().and_then(|e| e.to_str()).is_some_and(|e| matches!(e.to_lowercase().as_str(), "png" | "bmp"));
        if image && copy::checked_path(&src).is_ok() && src.symlink_metadata().is_ok_and(|m| m.is_file())
            && image::ImageReader::open(&src).and_then(|reader| reader.with_guessed_format()).ok()
                .and_then(|reader| reader.into_dimensions().ok()).is_some_and(|(w,h)| w > 0 && h > 0) {
            append(&mut plan, Kind::Shot, one(&src, &to.shots.join(id)));
        } else { plan.invalid(); }
    }

    // Only canonical settings of each edition, or its unambiguous old name. Never copy the
    // launcher's own account/config files. The old alias is consumed by its first edition.
    let mut used = BTreeSet::new();
    for v in cartridge::versions() {
        let Some(old) = settings_files(from, v).into_iter().find(|p| present(p) && !used.contains(p)) else { continue; };
        used.insert(old.clone());
        let target = game::ini_of(&to.data, v);
        if present(&target) { plan.report.conflicts += 1; continue; }
        let f = File::read(&old, &target).and_then(|f| {
            if f.expected.directory || f.expected.bytes > 1_048_576 { return Err("invalid settings file".into()); }
            read_ini(&old).map(|s| vec![f.transformed(settings_text(&s, v))])
        });
        append(&mut plan, Kind::Settings, f);
    }

    // Quick saves stay on their original slots, and safety copies beside their save. If any target differs,
    // it is a conflict, not a reason to overwrite or silently change the game’s active slot.
    for folder in children(&from.join("backups")) {
        let Some(id) = name(&folder) else { continue; };
        if id != crate::backups::STATES && !backup_names.contains_key(id) {
            plan.report.conflicts += 1;
            continue;
        }
        let kept = backup_names.get(id);
        let dest = to.backups().join(kept.map_or(id, |(name, ..)| name.as_str()));
        plan.seed(Kind::Backup, children(&dest));
        for src in children(&folder) {
            let Some(name) = name(&src) else { plan.invalid(); continue; };
            // Backup files only (timestamp.sav, timestamp/ for 3DS and quick states). Sidecars
            // travel with their original payload.
            let date = src.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            if date.is_empty() || !date.bytes().all(|b| b.is_ascii_digit()) { continue; }
            let target = dest.join(name);
            let added = if src.is_dir() {
                append(&mut plan, Kind::Backup, one(&src, &target))
            } else if src.extension().is_some_and(|e| e == "sav") {
                let group = (|| {
                    let mut files = Vec::new();
                    for ext in ["achievements.json", "marks.json"] {
                        let p = suffix(&src, ext);
                        if present(&p) { files.push(File::read(&p, &suffix(&target, ext))?); }
                    }
                    files.push(File::read(&src, &target)?);
                    Ok(files)
                })();
                append(&mut plan, Kind::Backup, group)
            } else { false };
            if added {
                plan.groups.last_mut().unwrap().required = kept.map(|(_, path, fp)| (path.clone(), fp.clone()));
            }
        }
    }
    let old_states = from.join("savestates");
    let dest_states = to.data.join("savestates");
    // Root state files and exactly the engine's mods fingerprint subdirectories. Keep mod
    // description alongside each state; it must not change a destination's existing description.
    let mut sets = vec![PathBuf::new()];
    sets.extend(children(&old_states).into_iter().filter_map(|p| {
        let n = name(&p)?;
        let hex = n.strip_prefix("mods-")?;
        (hex.len() == 16 && hex.bytes().all(|c| c.is_ascii_hexdigit())).then(|| PathBuf::from(n))
    }));
    for rel in sets {
        let a = old_states.join(&rel);
        let b = dest_states.join(&rel);
        let states = |d: &Path| children(d).into_iter().filter(|p| p.extension().is_some_and(|e| e == "state")).collect::<Vec<_>>();
        plan.seed(Kind::State, states(&b));
        for src in states(&a) {
            let Some(id) = name(&src) else { plan.invalid(); continue; };
            if !recognized_state(&src) || !cartridge::versions().iter().any(|v| id.strip_prefix(v.stem).and_then(|x| x.strip_prefix("-slot"))
                .and_then(|x| x.strip_suffix(".state")).is_some_and(|n| n.parse::<u32>().is_ok())) { plan.invalid(); continue; }
            let dst = b.join(id);
            let group = (|| {
                let mut files = Vec::new();
                for ext in ["png", "txt"] {
                    let p = suffix(&src, &format!("state.{ext}"));
                    if present(&p) { files.push(File::read(&p, &suffix(&dst, &format!("state.{ext}")))?); }
                }
                let description = a.join("mods.txt");
                if !rel.as_os_str().is_empty() && present(&description) && !plan.targets.contains(&b.join("mods.txt")) {
                    files.push(File::read(&description, &b.join("mods.txt"))?);
                }
                files.push(File::read(&src, &dst)?);
                Ok(files)
            })();
            append(&mut plan, Kind::State, group);
        }
    }
    Ok(plan)
}

pub fn inventory(to: &Paths, from: &Path) -> Result<Inventory, String> {
    let plan = plan(to, from)?;
    let token = plan.token();
    Ok(Inventory { report: plan.report, token })
}

pub fn import_reviewed(to: &Paths, from: &Path, token: &str) -> Result<Report, String> {
    let plan = plan(to, from)?;
    if plan.token() != token { return Err(fail("migrate.changed").into()); }
    let mut result = Report { duplicates: plan.report.duplicates, conflicts: plan.report.conflicts, skipped: plan.report.skipped, ..Default::default() };
    for group in plan.groups {
        if group.kind == Kind::Mod {
            let id = group.files.last().and_then(|m| name(&m.target)).unwrap_or_default().to_lowercase();
            if listed_enabled(&to.data).map_or(true, |ids| ids.contains(&id)) {
                result.failed += 1;
                continue;
            }
        }
        // Recheck every source and target *before* publishing any of the group's sidecars.
        if group.required.as_ref().is_some_and(|(path, fp)| copy::fingerprint(path).ok().as_ref() != Some(fp))
            || group.files.iter().any(|f| copy::fingerprint(&f.source).ok().as_ref() != Some(&f.expected)
            || (present(&f.target) && !f.matches_target())) {
            result.failed += 1;
            continue;
        }
        if group.files.iter().try_for_each(File::publish).is_ok() { result.add(group.kind, group.bytes()); }
        else { result.failed += 1; }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);

    struct Fixture(PathBuf, PathBuf, Paths);
    impl Fixture {
        fn new() -> Self {
            let root = std::env::temp_dir().canonicalize().unwrap()
                .join(format!("legacy-review-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
            fs::create_dir(&root).unwrap();
            let old = root.join("old");
            fs::create_dir_all(old.join("saves")).unwrap();
            let new = Paths { data: root.join("Data"), shots: root.join("Pictures"), local: root.join("Local"), single: false };
            Fixture(root, old, new)
        }
        fn put(&self, path: &str, data: impl AsRef<[u8]>) {
            let path = self.1.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, data).unwrap();
        }
        fn dest(&self, path: &str, data: impl AsRef<[u8]>) {
            let path = self.2.data.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, data).unwrap();
        }
        fn review(&self) -> Inventory { inventory(&self.2, &self.1).unwrap() }
        fn apply(&self, inv: &Inventory) -> Report { import_reviewed(&self.2, &self.1, &inv.token).unwrap() }
    }
    impl Drop for Fixture {
        fn drop(&mut self) { fs::remove_dir_all(&self.0).unwrap(); }
    }

    fn pixel(value: u8) -> Vec<u8> {
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(1, 1, image::Rgba([value, 0, 0, 255])))
            .write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        bytes.into_inner()
    }

    #[test]
    fn reviewed_copy_keeps_source_and_never_activates_mods() {
        let f = Fixture::new();
        let data = saves::tests_save();
        f.put("saves/fixture-one.sav", &data);
        f.put("saves/fixture-one.label.json", br#"{"name":"Fixture"}"#);
        f.put("saves/fixture-one.marks.json", br#"{"modified":true,"randomizer":"synthetic"}"#);
        f.put("saves/fixture-two.sav", &data);
        f.put("saves/invalid.sav", b"invalid");
        f.put("mods/visual/mod.ini", "[mod]\nname = Visual\n");
        f.put("screenshots/one.png", pixel(1));
        f.put("screenshots/two.png", pixel(1));
        f.put("ie2.ini", "[audio]\nvolume = 54\n[mods]\nenabled = visual\n[game]\nsave = unknown.sav\n");
        f.put("backups/fixture-one/1200.sav", &data);
        let mut state = [0u8; 48];
        state[..8].copy_from_slice(b"IE3STATE");
        f.put("savestates/ie2firestorm-slot1.state", state);
        f.put("savestates/ie2firestorm-slot1.state.txt", b"synthetic location");
        let before = copy::fingerprint(&f.1).unwrap();

        let inv = f.review();
        assert_eq!((inv.report.saves, inv.report.mods, inv.report.shots, inv.report.settings_count,
            inv.report.backups, inv.report.states), (1,1,1,1,1,1));
        assert_eq!(inv.report.duplicates, 2);
        assert!(inv.report.skipped >= 1);
        assert!(!f.2.data.exists()); // inventory is read-only
        let actual = f.apply(&inv);
        assert_eq!(actual, inv.report);
        let installed = f.2.saves().join("fixture-one.sav");
        assert_eq!(fs::read(&installed).unwrap(), data);
        assert!(saves::read_marks(&installed).imported && saves::read_marks(&installed).modified);
        assert_eq!(saves::read_randomizer(&installed).as_deref(), Some("synthetic"));
        assert!(f.2.data.join("backups/fixture-one/1200.sav").is_file());
        assert_eq!(copy::fingerprint(&f.1).unwrap(), before);
        let ini = fs::read_to_string(f.2.data.join("ie2firestorm.ini")).unwrap();
        assert_eq!(game::ini_get(&ini, "mods", "enabled").as_deref(), Some(""));
        assert_eq!(game::ini_get(&ini, "game", "save"), None);
        let again = f.review();
        let result = f.apply(&again);
        assert_eq!((result.saves, result.mods, result.shots, result.settings_count, result.backups, result.states), (0,0,0,0,0,0));
    }

    #[test]
    fn collisions_and_dangling_active_mods_are_not_replaced() {
        let f = Fixture::new();
        f.dest("ie2firestorm.ini", "\u{feff}[ mods ]\nenabled = active\n[mods]\nenabled = dangling\n");
        f.dest("mods/active/mod.ini", "[mod]\nname = Original\n");
        f.put("mods/replacement/mod.ini", "[mod]\nname = Original\n");
        f.put("mods/active/mod.ini", "[mod]\nname = Different\n");
        f.put("mods/dangling/mod.ini", "[mod]\nname = Dangling\n");
        f.put("mods/extra/mod.ini", "[mod]\nname = Extra\n");
        f.dest("saves/conflict.sav", b"existing content"); // the other save comes beside
        f.put("saves/conflict.sav", saves::tests_save());
        f.put("backups/conflict/900.sav", b"unrelated backup");
        f.put("ie2.ini", "[mods]\nenabled = extra\n");
        let old_ini = fs::read(f.2.data.join("ie2firestorm.ini")).unwrap();
        let old_mod = fs::read(f.2.data.join("mods/active/mod.ini")).unwrap();
        let inv = f.review();
        assert_eq!(inv.report.mods, 1);
        assert_eq!((inv.report.saves, inv.report.backups), (1, 1));
        assert!(inv.report.conflicts >= 3);
        let r = f.apply(&inv);
        assert_eq!(r.failed, 0);
        assert_eq!(fs::read(f.2.data.join("mods/active/mod.ini")).unwrap(), old_mod);
        assert_eq!(fs::read(f.2.data.join("ie2firestorm.ini")).unwrap(), old_ini);
        assert_eq!(fs::read(f.2.data.join("saves/conflict.sav")).unwrap(), b"existing content");
        assert!(!f.2.data.join("mods/dangling").exists());
        assert_eq!(fs::read(f.2.data.join("saves/conflict-1.sav")).unwrap(), saves::tests_save());
        assert!(!f.2.data.join("backups/conflict").exists());
    }

    #[test]
    fn another_save_of_the_same_name_comes_beside_with_its_name_marks_and_backups() {
        let f = Fixture::new();
        let mine = b"another game already here".to_vec();
        f.dest("saves/mark-1.sav", &mine);
        f.dest("saves/mark-2.label.json", br#"{"name":"Left alone"}"#); // orphan: its number is taken
        f.dest("backups/mark-3/100.sav", b"copy of a removed save"); // so is this one
        f.put("saves/mark-1.sav", saves::tests_save());
        f.put("saves/mark-1.label.json", br#"{"name":"Old game"}"#);
        f.put("backups/mark-1/900.sav", b"older copy");
        let before = copy::fingerprint(&f.1).unwrap();
        let inv = f.review();
        assert_eq!((inv.report.saves, inv.report.backups, inv.report.conflicts), (1, 1, 0));
        assert_eq!(f.apply(&inv), inv.report);
        assert_eq!(fs::read(f.2.saves().join("mark-1.sav")).unwrap(), mine);
        assert_eq!(fs::read(f.2.saves().join("mark-4.sav")).unwrap(), saves::tests_save());
        assert_eq!(fs::read(f.2.saves().join("mark-4.label.json")).unwrap(), br#"{"name":"Old game"}"#);
        assert!(saves::read_marks(&f.2.saves().join("mark-4.sav")).imported);
        assert_eq!(fs::read(f.2.data.join("backups/mark-4/900.sav")).unwrap(), b"older copy");
        assert!(!f.2.data.join("backups/mark-1").exists());
        assert_eq!(copy::fingerprint(&f.1).unwrap(), before);
        let again = f.review();
        assert_eq!((again.report.saves, again.report.backups), (0, 0)); // not a second time
        // Nor once it has been played: its bytes are no longer those of the old installation.
        let mut played = saves::tests_save().to_vec();
        played[0x100] ^= 1;
        f.dest("saves/mark-4.sav", &played);
        f.dest("saves/mark-1.sav", b"played too");
        assert_eq!(f.review().report.saves, 0);
    }

    #[test]
    fn an_import_cut_under_a_new_name_is_resumed_under_that_name() {
        let f = Fixture::new();
        f.dest("saves/mark-1.sav", b"another game already here");
        f.dest("saves/mark-2.sav.bak", b"copy of a save removed by hand"); // its number is taken
        f.put("saves/mark-1.sav", saves::tests_save());
        f.put("saves/mark-1.label.json", br#"{"name":"Old game"}"#);
        f.put("saves/mark-3.sav", b"not a save, but a name of the old installation");
        f.put("backups/mark-1/900.sav", b"older copy");
        let inv = f.review();
        f.apply(&inv);
        let save = f.2.saves().join("mark-4.sav");
        // Cut before the safety copies.
        fs::remove_dir_all(f.2.data.join("backups/mark-4")).unwrap();
        let inv = f.review();
        assert_eq!((inv.report.saves, inv.report.backups), (0, 1));
        f.apply(&inv);
        assert_eq!(fs::read(f.2.data.join("backups/mark-4/900.sav")).unwrap(), b"older copy");
        // Cut before the save itself, which comes last of its group.
        fs::remove_dir_all(f.2.data.join("backups/mark-4")).unwrap();
        fs::remove_file(&save).unwrap();
        let inv = f.review();
        assert_eq!((inv.report.saves, inv.report.backups), (1, 1));
        f.apply(&inv);
        assert_eq!(fs::read(&save).unwrap(), saves::tests_save());
        assert!(!f.2.saves().join("mark-5.sav").exists());
    }

    #[test]
    fn another_3ds_save_never_takes_the_folder_the_game_plays() {
        let f = Fixture::new();
        let v = cartridge::versions().iter().find(|v| v.is_3ds() && v.game == "ie3").unwrap();
        let file = saves::ie3_save_filename(v.code).unwrap();
        f.dest(&format!("saves/{}/save/{file}", v.stem), saves::tests_save_ie3(12));
        f.put(&format!("saves/{}/save/{file}", v.stem), saves::tests_save_ie3(27));
        let inv = f.review();
        assert_eq!((inv.report.saves, inv.report.conflicts), (1, 0));
        f.apply(&inv);
        assert_eq!(fs::read(f.2.saves().join(v.stem).join("save").join(file)).unwrap(), saves::tests_save_ie3(12));
        assert_eq!(fs::read(f.2.saves().join(format!("{}-1", v.stem)).join("save").join(file)).unwrap(), saves::tests_save_ie3(27));
    }

    #[test]
    fn rejects_changed_inventory_and_same_folder() {
        let f = Fixture::new();
        f.put("screenshots/one.png", pixel(2));
        let inv = f.review();
        f.put("screenshots/one.png", pixel(3));
        let e = import_reviewed(&f.2, &f.1, &inv.token).unwrap_err();
        assert_eq!(crate::error::code_of(&e).as_deref(), Some("migrate.changed"));
        assert!(!f.2.data.exists() && !f.2.shots.exists());
        fs::create_dir_all(f.2.saves()).unwrap();
        let e = inventory(&f.2, &f.2.data.join(".")).unwrap_err();
        assert_eq!(crate::error::code_of(&e).as_deref(), Some("migrate.sameFolder"));
    }

    #[test]
    fn copies_3ds_folder_as_a_unit_and_dedupes_payload() {
        let f = Fixture::new();
        let v = cartridge::versions().iter().find(|v| v.is_3ds() && v.game == "ie3").unwrap();
        let file = saves::ie3_save_filename(v.code).unwrap();
        let id = v.stem;
        let a = format!("saves/{id}/save/{file}");
        let b = format!("saves/{id}-3/save/{file}");
        f.put(&a, saves::tests_save_ie3(27));
        f.put(&b, saves::tests_save_ie3(27));
        f.put(&format!("saves/{id}-3/other.dat"), b"different auxiliary file");
        let inv = f.review();
        assert_eq!(inv.report.saves, 1);
        assert_eq!(inv.report.duplicates, 1);
        let r = f.apply(&inv);
        assert_eq!(r.saves, 1);
        assert!(saves::read_marks(&f.2.saves().join(id)).imported);
        assert!(f.2.data.join(a).is_file() && !f.2.data.join(b).exists());
    }

    #[cfg(unix)]
    #[test]
    fn linked_source_is_skipped_and_linked_destination_is_never_written() {
        let f = Fixture::new();
        f.put("screenshots/real.png", pixel(4));
        std::os::unix::fs::symlink(f.1.join("screenshots/real.png"), f.1.join("screenshots/link.png")).unwrap();
        f.put("mods/folder/mod.ini", "[mod]\nname = Fixture\n");
        // Source mods folder includes a link: entire mod must be skipped.
        std::os::unix::fs::symlink(f.1.join("screenshots/real.png"), f.1.join("mods/folder/link")).unwrap();
        let inv = f.review();
        assert_eq!((inv.report.mods, inv.report.shots), (0,1));
        assert!(inv.report.skipped >= 2);
        let r = f.apply(&inv);
        assert_eq!(r.shots,1);
        assert!(!f.2.shots.join("link.png").exists());
    }
}
