//! Mods (roadmap 2.3.e-4): one folder or `.zip` per mod in `mods/`, described by its `mod.ini`
//! (`[mod] name, version, author, description`), like the old launcher (`launcher/mods.cpp`,
//! format in ie2-recomp's `docs/modding/MODS.md`). The enabled mods and their order are in
//! `ie2firestorm.ini`: `[mods] enabled = a,b.zip` (the name of the folder or .zip).

use crate::error::fail;
use crate::game;
use serde::Serialize;
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ModInfo {
    /// The name of the folder or .zip in `mods/`, used as the identifier.
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
    pub enabled: bool,
    /// Comes with the game (the kit's mods/): enabled the first time, never uninstalled.
    pub builtin: bool,
    /// A translation of the game's text (`type = translation` in mod.ini): its language code ("en"), or "".
    pub language: String,
    /// The versions it is made for (`game` in mod.ini: "BEEF", "BEBF", "YEEF"); empty: every version of IE2.
    pub games: Vec<String>,
    /// Enabled, and another enabled mod replaces some of the same files (`conflicts`).
    pub conflicts: Vec<Conflict>,
    /// Made by the launcher's randomizer (its `randomizer.json`): the seed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub randomizer: Option<String>,
    /// A native mod (code: `mod.json` and a library, native_mods.rs).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub native: Option<crate::native_mods::NativeMod>,
    /// Enabled, but left out of an online session: it changes the game itself (`changes_the_game`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub off_online: bool,
}

/// Two enabled mods replace the same files, or change the same thing in one (`data.json`): the game takes the one later in the list
/// (`[mods] enabled`, the engine's `resolve` in runtime/src/mods.cpp).
#[derive(Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Conflict {
    /// The other mod.
    pub id: String,
    pub name: String,
    /// What both replace, as in the mod ("data_iz/logic/x.bin", "overlays/ov012.bin",
    /// "hd/textures/x.png", "romfs/ie3_a.fa", "include/x.bin", "music/x.wav", "arm9.bin"), in lower case;
    /// or a place in a file ("data_iz/logic/@/command.dat (row 344 0x04)"); at most `MAX_FILES`.
    pub files: Vec<String>,
    /// How many there are in all.
    pub count: usize,
    /// This mod's files are the ones the game uses (it comes later in the list).
    pub wins: bool,
}

/// The files listed for a conflict; the others are only counted.
const MAX_FILES: usize = 30;

/// What a mod replaces in the game, as the engine reads it: `files/<path>` and `overlays/ovNNN.bin`
/// (or their `.bps` patch), HD textures (`hd/textures/` or 3DS `textures/`, normalized to
/// `hd/textures/` so cross-layout packs detect conflicts), 3DS `romfs/` and `include/`, music, and
/// the data of the main program (`arm9.bin.bps` at the root, only ever a patch); the path from the mod's root, in lower case, without `.bps`. A `.zip`'s root is where its
/// mod.ini is.
pub fn replaced(path: &Path, zip: bool) -> std::collections::BTreeSet<String> {
    replaced_of(entries_of(path, zip))
}

/// The changes of a mod that add up with the other mods' (engine docs/modding/MODS.md « data.json »).
const DATA: &str = "data.json";
const MAX_DATA_BYTES: u64 = 8 * 1024 * 1024;

/// What a mod's `data.json` changes, named as the engine names it (`own` in runtime/src/mod_data.cpp): the
/// field of a row, a text, the entry of a pack. Two mods only get in each other's way on the same one.
fn data_changes(path: &Path, zip: bool) -> std::collections::BTreeSet<String> {
    let mut out = std::collections::BTreeSet::new();
    let bytes = if zip {
        let Some(mut archive) = std::fs::File::open(path).ok().and_then(|f| zip::ZipArchive::new(f).ok()) else { return out };
        let Some((root, _)) = zip_root(&archive, 1) else { return out };
        let mut bytes = Vec::new();
        let read = archive.by_name(&format!("{root}{DATA}")).ok().and_then(|f| f.take(MAX_DATA_BYTES).read_to_end(&mut bytes).ok());
        read.map(|_| bytes)
    } else {
        std::fs::File::open(path.join(DATA)).ok().and_then(|f| {
            let mut bytes = Vec::new();
            f.take(MAX_DATA_BYTES).read_to_end(&mut bytes).ok().map(|_| bytes)
        })
    };
    let Some(data) = bytes.and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()) else { return out };
    // A number as the engine reads it: "52" or "0x34".
    let number = |s: &str| s.strip_prefix("0x").map_or_else(|| s.parse().ok(), |h| u32::from_str_radix(h, 16).ok());
    let members = |v: &serde_json::Value| v.as_object().cloned().unwrap_or_default();
    // A file as the engine finds it: whatever the case, "@" for the folder of the cartridge's language.
    let plain = |file: String| {
        let file = file.replace('\\', "/").to_lowercase();
        match file.strip_prefix("data_iz/logic/").and_then(|f| f.split_once('/')) {
            Some((language, name)) if language.len() == 2 => format!("data_iz/logic/@/{name}"),
            _ => file,
        }
    };
    for (file, table) in members(&data["tables"]) {
        let file = plain(file);
        for (row, change) in members(&table["rows"]) {
            let Some(row) = number(&row) else { continue };
            if !change["copy"].is_null() {
                out.insert(format!("{file} (row {row})"));
            }
            for field in members(&change["set"]).keys() {
                if let Some(at) = number(field.split(':').next().unwrap_or_default()) {
                    out.insert(format!("{file} (row {row} 0x{at:02X})"));
                }
            }
        }
    }
    for (file, lines) in members(&data["texts"]) {
        let file = plain(file);
        out.extend(members(&lines).keys().filter_map(|l| number(l)).map(|l| format!("{file} (line {l})")));
    }
    for (file, entries) in members(&data["packs"]) {
        let file = plain(file);
        out.extend(members(&entries).keys().map(|e| format!("{file} (entry {e})")));
    }
    out
}

/// Inazuma Eleven 3: the rows that each table of a mod made here changes, beside its `mod.ini` (`write_rows`). Its engine
/// puts together the rows of the mods in use (`add_rows` in its runtime/src/mods.cpp).
const ROWS: &str = "rows.json";

/// Writes `ROWS`: the tables (their path in the archives) and the numbers of the rows that change.
pub fn write_rows(dir: &Path, tables: &std::collections::BTreeMap<String, std::collections::BTreeSet<u16>>) -> Result<(), String> {
    let path = dir.join(ROWS);
    if tables.is_empty() {
        let _ = std::fs::remove_file(&path);
        return Ok(());
    }
    std::fs::write(&path, serde_json::json!(tables).to_string()).map_err(|e| fail("fs.writeFailed").with("path", path.display()).detail(e).into())
}

/// The tables of `ROWS`, by their path in the mod, in lower case. None: not said, a table counts as a whole file.
fn rows_of(path: &Path) -> std::collections::BTreeMap<String, std::collections::BTreeSet<u16>> {
    let mut bytes = Vec::new();
    let read = std::fs::File::open(path.join(ROWS)).ok().and_then(|f| f.take(MAX_DATA_BYTES).read_to_end(&mut bytes).ok());
    let tables: std::collections::BTreeMap<String, std::collections::BTreeSet<u16>> = read.and_then(|_| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
    tables.into_iter().map(|(file, rows)| (format!("include/{}", file.to_lowercase()), rows)).collect()
}

/// The mod changes the game (its files, overlays or program), not only how it looks and sounds
/// (`hd/`, `music/`): the engine leaves the whole mod out online (`apply_mods` of
/// runtime/src/mods.cpp). Native mods are left out too.
fn changes_the_game(entries: &[String]) -> bool {
    entries.iter().map(|e| e.replace('\\', "/").to_lowercase()).any(|e| e.starts_with("files/") || e.starts_with("overlays/") || e == "arm9.bin.bps" || e == DATA)
}

/// The files of a mod, relative to its `mod.ini`.
fn entries_of(path: &Path, zip: bool) -> Vec<String> {
    let mut entries: Vec<String> = Vec::new();
    if zip {
        let Some(archive) = std::fs::File::open(path).ok().and_then(|f| zip::ZipArchive::new(f).ok()) else { return entries };
        let root = zip_root(&archive, 1).map(|(root, _)| root).unwrap_or_default();
        entries.extend(archive.file_names().map(slashes).filter(|n| !n.ends_with('/')).filter_map(|n| Some(n.strip_prefix(root.as_str())?.to_string())));
    } else {
        fn walk(dir: &Path, rel: &str, out: &mut Vec<String>) {
            for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                let name = format!("{rel}{}", e.file_name().to_string_lossy());
                if e.file_type().is_ok_and(|t| t.is_dir()) {
                    walk(&e.path(), &format!("{name}/"), out);
                } else {
                    out.push(name);
                }
            }
        }
        walk(path, "", &mut entries);
    }
    entries
}

fn replaced_of(entries: Vec<String>) -> std::collections::BTreeSet<String> {
    entries
        .into_iter()
        .map(|e| e.replace('\\', "/").to_lowercase())
        .filter(|e| e == "arm9.bin.bps" || ["files/", "overlays/", "hd/textures/", "textures/", "romfs/", "include/", "music/"].iter().any(|p| e.starts_with(p)))
        .map(|e| {
            let e = e.strip_suffix(".bps").map(String::from).unwrap_or(e);
            if let Some(rest) = e.strip_prefix("files/") {
                rest.to_string()
            } else if let Some(rest) = e.strip_prefix("textures/") {
                format!("hd/textures/{rest}")
            } else {
                e
            }
        })
        .collect()
}

/// Fills `conflicts` of the enabled mods of `list` (in `enabled` order).
fn find_conflicts(root: &Path, list: &mut [ModInfo], enabled: &[String]) {
    let order: Vec<usize> = enabled.iter().filter_map(|id| list.iter().position(|m| m.id == *id)).collect();
    let rows: Vec<_> = order.iter().map(|&i| rows_of(&root.join("mods").join(&list[i].id))).collect();
    let sets: Vec<std::collections::BTreeSet<String>> = order
        .iter()
        .map(|&i| {
            let (path, zip) = (root.join("mods").join(&list[i].id), is_zip(&list[i].id));
            let entries = entries_of(&path, zip);
            list[i].off_online = list[i].native.is_some() || changes_the_game(&entries);
            let mut set = if entries.iter().any(|e| e == DATA) { data_changes(&path, zip) } else { Default::default() };
            set.extend(replaced_of(entries));
            set
        })
        .collect();
    for (a, &i) in order.iter().enumerate() {
        let mut found = Vec::new();
        for (b, &j) in order.iter().enumerate() {
            if a == b {
                continue;
            }
            let both: Vec<String> = sets[a]
                .intersection(&sets[b])
                .flat_map(|file| match (rows[a].get(file), rows[b].get(file)) {
                    (Some(ours), Some(theirs)) => ours.intersection(theirs).map(|r| format!("{file} (row {r})")).collect(),
                    _ => vec![file.clone()],
                })
                .collect();
            if !both.is_empty() {
                found.push(Conflict { id: list[j].id.clone(), name: list[j].name.clone(), count: both.len(), files: both.into_iter().take(MAX_FILES).collect(), wins: a > b });
            }
        }
        list[i].conflicts = found;
    }
}

/// Sort key without capitals or accents ("Écho" before "Zulu").
fn sort_key(name: &str) -> String {
    name.to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' | 'á' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' => 'i',
            'ô' | 'ö' | 'ó' => 'o',
            'ù' | 'û' | 'ü' | 'ú' => 'u',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

fn is_zip(name: &str) -> bool {
    name.len() > 4 && name[name.len() - 4..].eq_ignore_ascii_case(".zip")
}

/// Maximum size of a `mod.ini` read from a .zip (guards against zip bombs).
const MAX_MOD_INI_BYTES: u64 = 64 * 1024;
/// Maximum number of entries unpacked from a 3DS `.zip` mod.
/// How many folders above a mod installing goes through: a .zip of a .zip's folder, or what Windows
/// makes when it unpacks one ("Mod/Mod/mod.ini").
const MAX_MOD_DEPTH: usize = 3;
const MAX_ZIP_MOD_ENTRIES: usize = 16_384;
/// Maximum uncompressed bytes unpacked from a 3DS `.zip` mod (1 GiB).
const MAX_ZIP_MOD_BYTES: u64 = 1024 * 1024 * 1024;

/// A plain mod entry name inside `mods/` (not empty, not hidden/dot-prefixed, no separators or `..`).
fn valid_id(id: &str) -> bool {
    !id.is_empty() && !id.starts_with('.') && !id.contains(['/', '\\']) && !id.contains("..")
}

/// A name inside a .zip; some Windows tools write it with backslashes.
fn slashes(name: &str) -> String {
    name.replace('\\', "/")
}

type ModArchive = zip::ZipArchive<std::fs::File>;

/// Where the mod is in a .zip: the folder of its `mod.ini` ("" at the top, else "name/"), and that
/// file's own name, looked for down to `depth` folders. The nearest to the top is the mod's; None
/// when there is none, or several as near (a pack of mods). What macOS adds (`__MACOSX/`) is no mod.
fn zip_root(archive: &ModArchive, depth: usize) -> Option<(String, String)> {
    let found = zip_mod_inis(archive, depth);
    match found.as_slice() {
        [one] => Some((slashes(one)[..one.len() - "mod.ini".len()].to_string(), one.clone())),
        _ => None,
    }
}

/// The `mod.ini` of a .zip that are the nearest to its top.
fn zip_mod_inis(archive: &ModArchive, depth: usize) -> Vec<String> {
    let all: Vec<(usize, &str)> = archive
        .file_names()
        .filter(|n| {
            let n = slashes(n);
            !n.starts_with("__MACOSX/") && n.rsplit('/').next().is_some_and(|f| f.eq_ignore_ascii_case("mod.ini"))
        })
        .map(|n| (slashes(n).matches('/').count(), n))
        .filter(|(at, _)| *at <= depth)
        .collect();
    let nearest = all.iter().map(|(at, _)| *at).min();
    all.iter().filter(|(at, _)| Some(*at) == nearest).map(|(_, n)| n.to_string()).collect()
}

/// The text of a `mod.ini`, whatever the editor it was written with: UTF-8, UTF-16 with its mark
/// ("Unicode" in Notepad), else Windows' Western European ("ANSI").
fn ini_text(bytes: &[u8]) -> String {
    let (text, _, wrong) = encoding_rs::UTF_8.decode(bytes); // a mark says otherwise
    if !wrong {
        return text.into_owned();
    }
    // Cut in the middle of a letter by the limit on its size: still UTF-8.
    match std::str::from_utf8(bytes) {
        Err(e) if e.error_len().is_none() => String::from_utf8_lossy(&bytes[..e.valid_up_to()]).into_owned(),
        _ => encoding_rs::WINDOWS_1252.decode(bytes).0.into_owned(),
    }
}

/// The game reads a `mod.ini` in UTF-8 only, with or without its mark.
fn ini_for_the_game(bytes: &[u8]) -> bool {
    std::str::from_utf8(bytes).is_ok()
}

fn mod_ini_bytes(path: &Path, zip: bool, depth: usize) -> Option<Vec<u8>> {
    if !zip {
        return std::fs::read(path.join("mod.ini")).ok();
    }
    let mut archive = zip::ZipArchive::new(std::fs::File::open(path).ok()?).ok()?;
    let (_, name) = zip_root(&archive, depth)?;
    let mut bytes = Vec::new();
    archive.by_name(&name).ok()?.take(MAX_MOD_INI_BYTES).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

/// The text of `mod.ini`: at the root of the folder, or in a .zip (at its root or in its only folder).
/// None in UTF-16, which the game cannot read: installing the mod writes it again.
fn read_mod_ini(path: &Path, zip: bool) -> Option<String> {
    let bytes = mod_ini_bytes(path, zip, 1)?;
    let wide = bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]);
    (!wide).then(|| ini_text(&bytes))
}

/// Identity of a directly usable mod in an older installation. This deliberately does not
/// install, unpack, enable or replace anything; archives needing conversion can be imported
/// separately through the normal mod installer after the player has reviewed its conflicts.
pub(crate) fn migration_identity(path: &Path) -> Option<(String, Option<String>)> {
    let id = path.file_name()?.to_str()?;
    if !valid_id(id) || id.contains(',') { return None; }
    let zip = is_zip(id) && path.is_file();
    if !zip && !path.is_dir() { return None; }
    let text = read_mod_ini(path, zip)?;
    let native = if zip { zip_manifest(path) } else { crate::native_mods::read_folder(path, crate::native_mods::platform()) };
    let games = games_of(&game::ini_get(&text, "mod", "game").unwrap_or_default(), native.as_ref());
    let supported: Vec<_> = crate::cartridge::versions().iter().filter(|v| fits_game(&games, v)).collect();
    if supported.is_empty() || (zip && (zip_has_manifest(path) || native.is_some() || supported.iter().any(|v| v.is_3ds())
        || !zip_for_the_game(path).unwrap_or(false) || check_zip_mod(path).is_err())) { return None; }
    let name = game::ini_get(&text, "mod", "name").filter(|n| !n.is_empty()).unwrap_or_else(|| id.into());
    Some((name.to_lowercase(), native.map(|n| n.id.to_lowercase()).filter(|n| !n.is_empty())))
}

/// The enabled mods, in their order (`[mods] enabled` in `ie2firestorm.ini`).
pub fn enabled_list(root: &Path) -> Vec<String> {
    enabled_in(&game::ini(root))
}

/// The `[mods] enabled` list of one version's settings file.
fn enabled_in(ini: &Path) -> Vec<String> {
    let text = std::fs::read_to_string(ini).unwrap_or_default();
    game::ini_get(&text, "mods", "enabled")
        .unwrap_or_default()
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

/// The mods in `mods/` made for the game played (IE2, IE1 or IE3 3DS, `fits_game`): first the
/// enabled ones in their order, then the others by name.
pub fn list(root: &Path) -> Vec<ModInfo> {
    list_for(root, game::version())
}

/// Version-explicit [`list`] that reads `v`'s INI without depending on global `game::version()`.
pub fn list_for(root: &Path, v: &crate::cartridge::Version) -> Vec<ModInfo> {
    let enabled = enabled_in(&game::ini_of(root, v));
    let mut out: Vec<ModInfo> = list_all_for(root, v).into_iter().filter(|m| fits_game(&m.games, v)).collect();
    find_conflicts(root, &mut out, &enabled);
    check_native_dependencies(&mut out);
    out
}

/// Fills the state of each native mod's dependencies from the other native mods of the list.
fn check_native_dependencies(list: &mut [ModInfo]) {
    let natives: Vec<(String, String, bool)> = list.iter().filter_map(|m| m.native.as_ref().filter(|n| !n.id.is_empty()).map(|n| (n.id.clone(), n.version.clone(), m.enabled))).collect();
    for m in list.iter_mut() {
        if let Some(n) = m.native.as_mut() {
            crate::native_mods::check_dependencies(n, &natives, newer_version);
        }
    }
}

/// Applies the kit's native-mod API version (`native_mods::kit_api_version`) to every native mod.
pub fn check_native_kit(list: &mut [ModInfo], kit: Option<u32>) {
    for n in list.iter_mut().filter_map(|m| m.native.as_mut()) {
        crate::native_mods::check_kit(n, kit);
    }
}

/// Why a native mod cannot be enabled here (`native.problem`), or None.
pub fn native_problem(root: &Path, v: &crate::cartridge::Version, id: &str, kit: Option<u32>) -> Option<String> {
    let mut list = list_for(root, v);
    list.retain(|m| m.id == id);
    check_native_kit(&mut list, kit);
    list.into_iter().next()?.native?.problem
}

/// The name of the `mod.json` beside the `mod.ini` of a .zip.
fn zip_manifest_name(archive: &ModArchive, depth: usize) -> Option<String> {
    let (root, _) = zip_root(archive, depth)?;
    let manifest = format!("{root}mod.json");
    archive.file_names().find(|n| slashes(n) == manifest).map(String::from)
}

/// A `.zip` holds a `mod.json` beside its `mod.ini` (a native mod that must be unpacked).
fn zip_has_manifest(path: &Path) -> bool {
    let archive = std::fs::File::open(path).ok().and_then(|f| zip::ZipArchive::new(f).ok());
    archive.is_some_and(|a| zip_manifest_name(&a, 1).is_some())
}

/// Presence, not successful JSON parsing, decides whether the archive/folder
/// contains a native-code manifest. Check the same mod root the installer
/// will use, including nested archive wrappers.
fn contains_native_manifest(path: &Path, dir: bool) -> bool {
    if dir { return path.join("mod.json").symlink_metadata().is_ok(); }
    std::fs::File::open(path).ok().and_then(|f| zip::ZipArchive::new(f).ok())
        .is_some_and(|a| zip_manifest_name(&a, MAX_MOD_DEPTH).is_some())
}

fn reject_native_platform(path: &Path, dir: bool, id: &str, os: &str) -> Result<(), String> {
    if let Some(problem) = crate::native_mods::platform_problem(os) {
        if contains_native_manifest(path, dir) {
            return Err(fail("mods.nativeBlocked").with("id", id).with("problem", problem).into());
        }
    }
    Ok(())
}

fn native_metadata(path: &Path, zip: bool, id: &str) -> Option<crate::native_mods::NativeMod> {
    let os = crate::native_mods::platform();
    let mut native = if zip { zip_has_manifest(path).then(|| crate::native_mods::zipped(id)) }
        else { crate::native_mods::read_folder(path, os) }?;
    crate::native_mods::check_platform(&mut native, os);
    Some(native)
}

/// The manifest of a native mod still in its `.zip` (what it says, not whether its library is there).
fn zip_manifest(path: &Path) -> Option<crate::native_mods::NativeMod> {
    let mut archive = zip::ZipArchive::new(std::fs::File::open(path).ok()?).ok()?;
    let name = zip_manifest_name(&archive, MAX_MOD_DEPTH)?;
    let mut bytes = Vec::new();
    archive.by_name(&name).ok()?.take(MAX_MOD_INI_BYTES * 4).read_to_end(&mut bytes).ok()?;
    Some(crate::native_mods::parse(&bytes, crate::native_mods::platform(), |_| None))
}

/// Moves an enabled mod one place earlier (`step` -1) or later (1) in the load order: of two
/// mods that replace the same file, the game takes the later one.
pub fn move_enabled(root: &Path, id: &str, step: i32) -> Result<(), String> {
    move_enabled_for(root, game::version(), id, step)
}

/// Version-explicit [`move_enabled`] operating on `v`'s INI file.
pub fn move_enabled_for(root: &Path, v: &crate::cartridge::Version, id: &str, step: i32) -> Result<(), String> {
    let ini = game::ini_of(root, v);
    let mut enabled = enabled_in(&ini);
    let Some(at) = enabled.iter().position(|e| e == id) else { return Err(fail("mods.notEnabled").with("id", id).into()) };
    let to = at as i64 + step.signum() as i64;
    if to < 0 || to >= enabled.len() as i64 {
        return Ok(());
    }
    enabled.swap(at, to as usize);
    write_enabled_in(&ini, &enabled)
}

/// Every mod in `mods/`, whatever its game.
pub fn list_all(root: &Path) -> Vec<ModInfo> {
    list_all_for(root, game::version())
}

/// Version-explicit [`list_all`] using `v`'s `[mods] enabled` list for ordering and enabled flags.
pub fn list_all_for(root: &Path, v: &crate::cartridge::Version) -> Vec<ModInfo> {
    let enabled = enabled_in(&game::ini_of(root, v));
    let Ok(entries) = std::fs::read_dir(root.join("mods")) else { return Vec::new() };
    let mut out: Vec<ModInfo> = entries
        .flatten()
        .filter_map(|e| {
            let id = e.file_name().to_string_lossy().into_owned();
            let zip = is_zip(&id);
            let dir = e.file_type().ok()?.is_dir();
            if (!zip && !dir) || id.contains(',') || id.starts_with('.') {
                return None;
            }
            let text = read_mod_ini(&e.path(), zip)?; // without mod.ini, it is not a mod
            let get = |k: &str| game::ini_get(&text, "mod", k).unwrap_or_default();
            let name = Some(get("name")).filter(|n| !n.is_empty()).unwrap_or_else(|| id.clone());
            let language = if get("type") == "translation" { get("language") } else { String::new() };
            let randomizer = if zip { None } else { crate::randomizer::manifest_of(&e.path()).map(|m| m.seed) };
            let native = native_metadata(&e.path(), zip, &id);
            let games = games_of(&get("game"), native.as_ref());
            Some(ModInfo { enabled: enabled.contains(&id), name, version: get("version"), author: get("author"), description: get("description"), id, builtin: false, language, games, conflicts: Vec::new(), randomizer, native, off_online: false })
        })
        .collect();
    out.sort_by_key(|m| (enabled.iter().position(|e| *e == m.id).unwrap_or(usize::MAX), sort_key(&m.name)));
    out
}

/// Enables or disables a mod: the list in the version's INI is rewritten (an enabled mod goes last).
pub fn set_enabled(root: &Path, id: &str, on: bool) -> Result<(), String> {
    set_enabled_for(root, game::version(), id, on)
}

/// Version-explicit [`set_enabled`] operating on `v`'s INI file.
pub fn set_enabled_for(root: &Path, v: &crate::cartridge::Version, id: &str, on: bool) -> Result<(), String> {
    set_enabled_for_platform(root, v, id, on, crate::native_mods::platform())
}

fn set_enabled_for_platform(root: &Path, v: &crate::cartridge::Version, id: &str, on: bool, os: &str) -> Result<(), String> {
    let Some(m) = list_for(root, v).into_iter().find(|m| m.id == id) else {
        return Err(fail("mods.notInFolder").with("id", id).into());
    };
    if on {
        let path = root.join("mods").join(id);
        reject_native_platform(&path, path.is_dir(), id, os)?;
        if let Some(problem) = m.native.and_then(|n| n.problem) {
            return Err(fail("mods.nativeBlocked").with("id", id).with("problem", problem).into());
        }
    }
    let ini = game::ini_of(root, v);
    let mut enabled = enabled_in(&ini);
    enabled.retain(|e| e != id);
    if on {
        enabled.push(id.to_string());
    }
    write_enabled_in(&ini, &enabled)
}

// ---------- installing and uninstalling: same rules as the old launcher (launcher/mods.cpp) ----------
// Installing copies the folder or .zip into mods/ (the original is not touched). A mod.ini is
// required, and its `game` (if given) must name a version of the game played (BEEF Firestorm,
// BEBF Blizzard: "BEEF, BEBF" for both; YEEF for IE1; AXGP... for IE3 3DS; the game turns off a
// mod made for another version). The other copies of the same mod (same name in mod.ini, version
// not newer) give it their place in the list. On 3DS, `.zip` mods are unpacked into a folder in
// `mods/` because the 3DS engine loads mod directories; DS `.zip` mods stay `.zip`, but native ones
// (a library is loaded from a folder only).
// Uninstalling sets the mod aside in mods/.deleted/ (nothing is erased for good).

/// `game` of a mod.ini fits a game the launcher knows: empty (any version of IE2) or a list
/// naming one of its versions (IE2's, IE1's or IE3 3DS's).
pub fn fits_ie2(game: &str) -> bool {
    let codes = codes(game);
    codes.is_empty() || codes.iter().any(|c| crate::cartridge::version_of(c).is_some())
}

/// A mod's game codes fit the game of version `v`: one of them is a version played by the same
/// engine game (Firestorm and Blizzard of one region, or all 6 EU IE3 3DS editions:
/// `Version::config`), or there are none and `v` is IE2 (every mod made before IE1 was supported
/// is IE2's). An IE2 mod is never shown nor enabled for IE1 or IE3, nor the reverse; a mod of the
/// French cartridges is not one of the European ones (its text, its addresses).
pub fn fits_game(games: &[String], v: &crate::cartridge::Version) -> bool {
    if games.is_empty() {
        return v.game == crate::cartridge::versions()[0].game;
    }
    games.iter().any(|c| crate::cartridge::version_of(c).is_some_and(|x| x.config == v.config))
}

/// The game codes of a `game` line ("BEEF, BEBF"), as the game reads them (runtime/src/mods.cpp).
fn codes(game: &str) -> Vec<&str> {
    game.split(|c: char| ",; \t".contains(c)).filter(|c| !c.is_empty()).collect()
}

/// The game codes of a mod: its mod.ini's `game`. Empty there, a native mod says them in
/// `mod.json` (`games`), and with none there either it runs on every DS game, as the engine loads
/// it (an empty `game` means IE2 only for the data mods, which are older than IE1's support).
fn games_of(game: &str, native: Option<&crate::native_mods::NativeMod>) -> Vec<String> {
    let named: Vec<String> = codes(game).into_iter().map(String::from).collect();
    match native {
        Some(n) if named.is_empty() && !n.games.is_empty() => n.games.clone(),
        Some(_) if named.is_empty() => crate::cartridge::versions().iter().filter(|v| !v.is_3ds()).map(|v| v.code.to_string()).collect(),
        _ => named,
    }
}

/// A folder name without forbidden characters or commas (the mod list is comma-separated).
fn folder_name(s: &str) -> String {
    let mut out: String = s.chars().map(|c| if ",/\\:*?\"<>|".contains(c) { '-' } else { c }).collect();
    // "5421 - Name": the number from a list of releases means nothing.
    if let Some(i) = out.find(|c: char| !c.is_ascii_digit()) {
        if i > 0 && out[i..].starts_with(" - ") {
            out = out[i + 3..].to_string();
        }
    }
    out.chars().take(96).collect::<String>().trim().to_string()
}

/// a is a newer version than b ("1.10" > "1.9").
fn newer_version(a: &str, b: &str) -> bool {
    let parts = |v: &str| v.split('.').map(String::from).collect::<Vec<_>>();
    let (pa, pb) = (parts(a), parts(b));
    for i in 0..pa.len().max(pb.len()) {
        let x = pa.get(i).map_or("0", |s| s.as_str());
        let y = pb.get(i).map_or("0", |s| s.as_str());
        match (x.parse::<u64>(), y.parse::<u64>()) {
            (Ok(m), Ok(n)) if m != n => return m > n,
            (Ok(_), Ok(_)) => {}
            _ if x != y => return x > y,
            _ => {}
        }
    }
    false
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let ft = e.file_type()?;
        if ft.is_symlink() {
            continue;
        }
        let target = to.join(e.file_name());
        if ft.is_dir() {
            copy_dir(&e.path(), &target)?;
        } else if ft.is_file() {
            std::fs::copy(e.path(), target)?;
        }
    }
    Ok(())
}

/// Validates a relative path from a `.zip` archive (no traversal, no absolute path, no drive prefix).
fn safe_zip_rel(raw: &str) -> std::io::Result<PathBuf> {
    let norm = raw.replace('\\', "/");
    if norm.contains('\0') || norm.contains(':') || norm.starts_with('/') {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "unsafe zip entry path"));
    }
    let mut out = PathBuf::new();
    for comp in Path::new(&norm).components() {
        match comp {
            std::path::Component::Normal(c) => out.push(c),
            _ => return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "unsafe zip entry path")),
        }
    }
    if out.as_os_str().is_empty() {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "empty zip entry path"));
    }
    Ok(out)
}

/// Maximum uncompressed bytes of a `.zip` the game reads as it is: the engine's own limit
/// (`kMaxZipContents`).
const MAX_ZIP_KEPT_BYTES: u64 = 2 * 1024 * 1024 * 1024;

/// A `.zip` kept as it is: refused when a name leaves the mod's folder, or when it says it holds
/// too much. Nothing is unpacked on the disk, but everything is read, which checks its checksums.
fn check_zip_mod(from: &Path) -> std::io::Result<()> {
    let bad = |why: &str| std::io::Error::new(std::io::ErrorKind::InvalidData, why.to_string());
    let mut archive = zip::ZipArchive::new(std::fs::File::open(from)?).map_err(|e| bad(&e.to_string()))?;
    if archive.len() > MAX_ZIP_MOD_ENTRIES {
        return Err(bad("zip mod has too many entries"));
    }
    // What the .zip says it holds, then what it does hold.
    let (mut said, mut total): (u64, u64) = (0, 0);
    for i in 0..archive.len() {
        let f = archive.by_index(i).map_err(|e| bad(&e.to_string()))?;
        said = said.saturating_add(f.size());
        let name = f.name().trim_end_matches(['/', '\\']);
        if !name.is_empty() {
            safe_zip_rel(name)?;
        }
        if said > MAX_ZIP_KEPT_BYTES {
            return Err(bad("zip mod exceeds size limit"));
        }
        total += std::io::copy(&mut f.take(MAX_ZIP_KEPT_BYTES - total + 1), &mut std::io::sink())?;
        if total > MAX_ZIP_KEPT_BYTES {
            return Err(bad("zip mod exceeds size limit"));
        }
    }
    Ok(())
}

/// The game reads this .zip as it is: the mod at its top or in the one folder everything is in, and
/// a `mod.ini` in its encoding.
fn zip_for_the_game(from: &Path) -> Option<bool> {
    let archive = zip::ZipArchive::new(std::fs::File::open(from).ok()?).ok()?;
    let (root, _) = zip_root(&archive, MAX_MOD_DEPTH)?;
    let placed = root.matches('/').count() <= 1 && archive.file_names().map(slashes).all(|n| n.ends_with('/') || n.starts_with(&root));
    Some(placed && ini_for_the_game(&mod_ini_bytes(from, true, MAX_MOD_DEPTH)?))
}

/// Why a .zip given as a mod cannot be one, before anything else is said about it.
fn zip_problem(from: &Path, file: &str) -> Option<crate::error::Fail> {
    let damaged = || Some(fail("mods.zipDamaged").with("file", file));
    let Some(mut archive) = std::fs::File::open(from).ok().and_then(|f| zip::ZipArchive::new(f).ok()) else { return damaged() };
    match zip_mod_inis(&archive, MAX_MOD_DEPTH).as_slice() {
        [] => Some(fail("mods.noModIni").with("file", file)),
        [one] => match archive.by_name(one) {
            Ok(_) => None,
            Err(zip::result::ZipError::UnsupportedArchive(why)) if why == zip::result::ZipError::PASSWORD_REQUIRED => Some(fail("mods.zipPassword").with("file", file)),
            Err(_) => damaged(),
        },
        _ => Some(fail("mods.several").with("file", file)),
    }
}

/// The mod in a folder: the folder itself, else the nearest one inside that has a `mod.ini`.
fn mod_folder(from: &Path, file: &str) -> Result<PathBuf, crate::error::Fail> {
    let mut level = vec![from.to_path_buf()];
    for _ in 0..=MAX_MOD_DEPTH {
        let mut found: Vec<PathBuf> = level.iter().filter(|d| d.join("mod.ini").is_file()).cloned().collect();
        match found.len() {
            0 => {}
            1 => return Ok(found.remove(0)),
            _ => return Err(fail("mods.several").with("file", file)),
        }
        let inside = |d: &PathBuf| std::fs::read_dir(d).into_iter().flatten().flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path()).collect::<Vec<_>>();
        level = level.iter().flat_map(inside).take(1000).collect();
    }
    Err(fail("mods.noModIni").with("file", file))
}

/// Safely unpacks a `.zip` mod into directory `to` (stripping the folders around `mod.ini`, skipping symlinks, guarding against zip-slip and zip bombs) for 3DS mods.
fn extract_zip_mod(from: &Path, to: &Path, most: u64) -> std::io::Result<()> {
    let mut archive = zip::ZipArchive::new(std::fs::File::open(from)?)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    if archive.len() > MAX_ZIP_MOD_ENTRIES {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "zip mod has too many entries"));
    }
    let root = zip_root(&archive, MAX_MOD_DEPTH).map(|(root, _)| root).unwrap_or_default();
    std::fs::create_dir_all(to)?;
    let mut total_bytes: u64 = 0;
    for i in 0..archive.len() {
        let f = archive.by_index(i).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        let raw_name = f.name().to_string();
        let trimmed = raw_name.trim_end_matches(['/', '\\']);
        if trimmed.is_empty() {
            continue;
        }
        // Reject path traversal anywhere in the archive before ignoring directories or wrapper siblings.
        let _ = safe_zip_rel(trimmed)?;
        if f.is_dir() || f.unix_mode().is_some_and(|m| (m & 0o170000) == 0o120000) {
            continue;
        }
        let norm = raw_name.replace('\\', "/");
        let Some(rel_str) = norm.strip_prefix(root.as_str()) else {
            continue;
        };
        if rel_str.is_empty() {
            continue;
        }
        let rel = safe_zip_rel(rel_str)?;
        let dst = to.join(&rel);
        if let Some(parent) = dst.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let remaining = most.saturating_sub(total_bytes);
        let mut limited = f.take(remaining.saturating_add(1));
        let mut out_file = std::fs::File::create(&dst)?;
        let written = std::io::copy(&mut limited, &mut out_file)?;
        if written > remaining {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "zip mod exceeds size limit"));
        }
        total_bytes += written;
    }
    Ok(())
}

/// The `mod.ini` of an unpacked or copied mod under the name and in the encoding the game reads.
fn tidy_ini(dir: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let ini = dir.join("mod.ini");
    if !ini.is_file() {
        let other = std::fs::read_dir(dir)?.flatten().find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case("mod.ini"));
        if let Some(e) = other {
            std::fs::rename(e.path(), &ini)?;
        }
    }
    if ini_for_the_game(bytes) {
        return Ok(());
    }
    std::fs::write(&ini, ini_text(bytes))
}

/// The language of the game's text (roadmap 4.2.b): the translation mod `id` is enabled and
/// the other translations turned off; `None` turns them all off (the cartridge's own text).
pub fn set_translation(root: &Path, id: Option<&str>) -> Result<(), String> {
    set_translation_for(root, game::version(), id)
}

/// Version-explicit [`set_translation`] operating on `v`'s INI file.
pub fn set_translation_for(root: &Path, v: &crate::cartridge::Version, id: Option<&str>) -> Result<(), String> {
    set_translation_for_platform(root, v, id, crate::native_mods::platform())
}

fn set_translation_for_platform(root: &Path, v: &crate::cartridge::Version, id: Option<&str>, os: &str) -> Result<(), String> {
    let all = list_for(root, v);
    if let Some(id) = id {
        if !all.iter().any(|m| m.id == id && !m.language.is_empty()) {
            return Err(fail("mods.notInFolder").with("id", id).into());
        }
        let path = root.join("mods").join(id);
        reject_native_platform(&path, path.is_dir(), id, os)?;
    }
    let others: Vec<&str> = all.iter().filter(|m| !m.language.is_empty() && Some(m.id.as_str()) != id).map(|m| m.id.as_str()).collect();
    let ini = game::ini_of(root, v);
    let mut enabled = enabled_in(&ini);
    enabled.retain(|e| !others.contains(&e.as_str()));
    if let Some(id) = id {
        if !enabled.iter().any(|e| e == id) {
            enabled.push(id.to_string());
        }
    }
    write_enabled_in(&ini, &enabled)
}

/// The names of the folders the editor writes this player's own changes in (`editor`, `editor-ie1`…).
fn editor_id(id: &str) -> bool {
    let id = id.to_lowercase(); // Windows and macOS take `Editor` for `editor`
    id == crate::editor::MOD_ID || id.strip_prefix(crate::editor::MOD_ID).is_some_and(|rest| rest.starts_with('-'))
}

/// `id` holds this player's own changes: a mod received from someone else never takes its place.
fn made_by_the_editor(mods: &Path, id: &str) -> bool {
    editor_id(id) && mods.join(id).join("editor.json").is_file()
}

fn set_aside(mods: &Path, id: &str) -> Result<(), String> {
    let bin = mods.join(".deleted");
    std::fs::create_dir_all(&bin).map_err(|e| e.to_string())?;
    let name = (0..).map(|n| if n == 0 { id.to_string() } else { format!("{n}-{id}") }).find(|f| !bin.join(f).exists()).unwrap();
    std::fs::rename(mods.join(id), bin.join(name)).map_err(|e| fail("mods.removeFailed").with("id", id).detail(e).into())
}

fn write_enabled_in(path: &Path, list: &[String]) -> Result<(), String> {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    crate::paths::write_whole(path, game::ini_set(&text, "mods", "enabled", &list.join(","))).map_err(|e| fail("fs.writeFailed").with("path", path.display()).detail(e).into())
}

/// What the installation did, for the message on screen.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Installed {
    pub id: String,
    pub name: String,
    /// A version of the same mod was already there: it is replaced.
    pub replaced: bool,
}

pub fn install(root: &Path, from: &Path) -> Result<Installed, String> {
    install_for(root, game::version(), from)
}

/// Version-explicit [`install`] targeting `v` without depending on global `game::version()`.
pub fn install_for(root: &Path, v: &crate::cartridge::Version, from: &Path) -> Result<Installed, String> {
    install_for_with(root, v, from, |_, _| Ok(()))
}

/// [`install_for`], with `finish` given the copy of the mod and its name before it takes its place: what it refuses
/// is not installed, and nothing is replaced.
pub fn install_for_with(root: &Path, v: &crate::cartridge::Version, from: &Path, finish: impl FnOnce(&Path, &str) -> Result<(), String>) -> Result<Installed, String> {
    install_finished(root, v, from, crate::native_mods::platform(), finish)
}

#[cfg(test)]
fn install_for_platform(root: &Path, v: &crate::cartridge::Version, from: &Path, os: &str) -> Result<Installed, String> {
    install_finished(root, v, from, os, |_, _| Ok(()))
}

fn install_finished(root: &Path, v: &crate::cartridge::Version, from: &Path, os: &str, finish: impl FnOnce(&Path, &str) -> Result<(), String>) -> Result<Installed, String> {
    let file = from.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let dir = from.is_dir();
    if !dir && !is_zip(&file) {
        return Err(fail("mods.notAMod").into());
    }
    let folder = if dir { mod_folder(from, &file)? } else { from.to_path_buf() };
    let from = folder.as_path();
    let file = from.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or(file);
    if !dir {
        if let Some(problem) = zip_problem(from, &file) {
            return Err(problem.into());
        }
    }
    reject_native_platform(from, dir, &file, os)?;
    let ini = mod_ini_bytes(from, !dir, MAX_MOD_DEPTH).ok_or_else(|| fail(if dir { "mods.noModIni" } else { "mods.zipDamaged" }).with("file", &file))?;
    let text = ini_text(&ini);
    let game = game::ini_get(&text, "mod", "game").unwrap_or_default();
    // A mod of the other game (IE1 while IE2 is played, or IE2 while IE3 is played) would be installed but never shown.
    let native = if dir { crate::native_mods::read_folder(from, crate::native_mods::platform()) } else { zip_manifest(from) };
    // The game loads a library from a folder only: a native mod shared as a .zip is unpacked. So is
    // a .zip put together in a way the game does not read.
    let unpack = !dir && (v.is_3ds() || native.is_some() || !zip_for_the_game(from).unwrap_or(false));
    let mine = games_of(&game, native.as_ref());
    if !fits_ie2(&game) || !fits_game(&mine, v) {
        // The codes it says, the versions it fits (Firestorm's mods fit Blizzard) and the one open: the interface names them.
        let fits: Vec<&str> = crate::cartridge::versions().iter().filter(|x| fits_game(&mine, x)).map(|x| x.code).collect();
        let fits = fits.join(", ");
        let name = game::ini_get(&text, "mod", "name").filter(|n| !n.is_empty()).unwrap_or_else(|| file.clone());
        let made_for = if mine.is_empty() { fits.clone() } else { mine.join(", ") };
        return Err(fail("mods.otherGame").with("name", name).with("game", made_for).with("fits", fits).with("current", v.code).into());
    }
    let id = if dir {
        folder_name(&file)
    } else {
        let stem = folder_name(from.file_stem().map(|s| s.to_string_lossy()).unwrap_or_default().as_ref());
        if stem.is_empty() {
            String::new()
        } else if unpack {
            stem
        } else {
            format!("{stem}.zip")
        }
    };
    if !valid_id(&id) {
        return Err(fail("mods.notAMod").into());
    }
    let mods = root.join("mods");
    let mut id = id;
    let mut target = mods.join(&id);
    if target.exists() && std::fs::canonicalize(&target).ok() == std::fs::canonicalize(from).ok() {
        return Err(fail("mods.alreadyThere").with("id", id).into());
    }
    // A folder may be the player's own copy of their changes, put back; a .zip comes from someone else.
    if editor_id(&id) && (!dir || made_by_the_editor(&mods, &id)) {
        id = format!("shared-{id}");
        target = mods.join(&id);
    }
    std::fs::create_dir_all(&mods).map_err(|e| e.to_string())?;
    let tmp = mods.join(".copy");
    let _ = std::fs::remove_dir_all(&tmp);
    let _ = std::fs::remove_file(&tmp);
    let copied = if dir {
        copy_dir(from, &tmp)
    } else if unpack {
        extract_zip_mod(from, &tmp, if v.is_3ds() { MAX_ZIP_MOD_BYTES } else { MAX_ZIP_KEPT_BYTES })
    } else {
        check_zip_mod(from).and_then(|()| std::fs::copy(from, &tmp).map(|_| ()))
    };
    let copied = copied.and_then(|()| if tmp.is_dir() { tidy_ini(&tmp, &ini) } else { Ok(()) });
    if let Err(e) = copied {
        let _ = std::fs::remove_dir_all(&tmp);
        let _ = std::fs::remove_file(&tmp);
        // What the .zip itself says when its bytes do not match: "Invalid checksum", a cut stream.
        let says = e.to_string();
        let inside = !dir && (matches!(e.kind(), std::io::ErrorKind::InvalidInput | std::io::ErrorKind::UnexpectedEof) || ["checksum", "deflate"].iter().any(|w| says.contains(w)));
        return Err(if inside { fail("mods.zipDamaged").with("file", &file) } else { fail("mods.copyFailed").detail(e) }.into());
    }
    // Recheck the staged copy before replacing anything; even a source that
    // changed while being copied cannot introduce an unsupported manifest.
    if let Err(error) = reject_native_platform(&tmp, tmp.is_dir(), &id, os) {
        let _ = std::fs::remove_dir_all(&tmp);
        let _ = std::fs::remove_file(&tmp);
        return Err(error);
    }
    let called = game::ini_get(&text, "mod", "name").filter(|n| !n.is_empty()).unwrap_or_else(|| id.clone());
    if let Err(error) = finish(&tmp, &called) {
        let _ = std::fs::remove_dir_all(&tmp);
        let _ = std::fs::remove_file(&tmp);
        return Err(error);
    }
    let mut replaced = target.exists();
    if replaced {
        set_aside(&mods, &id)?;
    }
    std::fs::rename(&tmp, &target).map_err(|e| fail("mods.copyFailed").detail(e))?;

    // The other copies of the same mod give it their place.
    let all = list_for(root, v);
    let added = all.iter().find(|m| m.id == id).ok_or(fail("mods.unreadable"))?;
    let (name, version) = (added.name.clone(), added.version.clone());
    let ini = game::ini_of(root, v);
    let mut enabled = enabled_in(&ini);
    for old in all.iter().filter(|m| m.id != id && m.name == name && !made_by_the_editor(&mods, &m.id) && !newer_version(&m.version, &version)) {
        set_aside(&mods, &old.id)?;
        replaced = true;
        if let Some(i) = enabled.iter().position(|e| *e == old.id) {
            if enabled.contains(&id) {
                enabled.remove(i);
            } else {
                enabled[i] = id.clone();
            }
        }
    }
    write_enabled_in(&ini, &enabled)?;
    Ok(Installed { id, name, replaced })
}

// ---------- sharing a mod ----------

/// After a save in the editor: its mod is enabled, or, with nothing changed any more (`count` 0), turned off and
/// taken away when its folder holds only the editor's own two files.
pub fn editor_saved(root: &Path, v: &crate::cartridge::Version, id: &str, count: usize) -> Result<(), String> {
    set_enabled_for(root, v, id, count > 0)?;
    let dir = root.join("mods").join(id);
    if count == 0 && entries_of(&dir, false).iter().all(|n| n == "editor.json" || n == "mod.ini") {
        std::fs::remove_dir_all(&dir).map_err(|e| String::from(fail("mods.removeFailed").with("id", id).detail(e)))?;
    }
    Ok(())
}

/// `dir` is an IE3 editor mod just received: its tables are still to be made from the cartridge here.
pub fn holds_only_values(dir: &Path) -> bool {
    dir.join("editor.json").is_file() && !dir.join("include").exists()
}

/// Writes the mod `id` as the one `.zip` to share, in a folder of its name. Nothing of the game goes in: a
/// whole file of the game becomes a patch over the cartridge's (`game_file`), and what cannot be one is refused.
/// A mod that is a .zip already is checked, then copied. The editor's mod is called "Editor" at everyone's:
/// it leaves under the name the player gave the .zip.
pub fn export(root: &Path, id: &str, to: &Path, mut game_file: impl FnMut(&str) -> Option<Vec<u8>>) -> Result<(), String> {
    use std::io::Write;
    let from = root.join("mods").join(id);
    if !valid_id(id) || !from.exists() {
        return Err(fail("mods.notInFolder").with("id", id).into());
    }
    let whole = |name: &str| String::from(fail("mods.exportWhole").with("file", name));
    let failed = |e: String| String::from(fail("fs.writeFailed").with("path", to.display()).detail(e));
    let zip = is_zip(id);
    let mut names = entries_of(&from, zip);
    names.sort();
    // IE3's editor mod holds tables of the game, made from `editor.json`: only the changes leave, and the one who
    // receives them makes the tables from their own cartridge (`holds_only_values`).
    if !zip && from.join("editor.json").is_file() {
        names.retain(|n| !n.replace('\\', "/").to_lowercase().starts_with("include/"));
    }
    let mut patched: Vec<(String, Vec<u8>)> = Vec::new();
    for name in &names {
        let at = name.replace('\\', "/");
        let low = at.to_lowercase();
        let game = ["files/", "overlays/", "romfs/", "include/", "loose/"].iter().any(|p| low.starts_with(p)) || low == "arm9.bin" || low == "code.bin";
        if !game || low.ends_with(".bps") {
            continue;
        }
        let base = if zip || !low.starts_with("files/") { None } else { game_file(&at["files/".len()..]) };
        let base = base.ok_or_else(|| whole(name))?;
        let mine = std::fs::read(from.join(name)).map_err(|e| failed(e.to_string()))?;
        patched.push((name.clone(), crate::editor::bps(&base, &mine)));
    }
    let called = to
        .file_stem()
        .map(|s| folder_name(&s.to_string_lossy()).replace(char::is_control, " "))
        .filter(|s| made_by_the_editor(&root.join("mods"), id) && valid_id(s) && !editor_id(s));
    let tmp = to.with_extension("zip.part");
    let write = || -> Result<(), String> {
        if zip {
            return std::fs::copy(&from, &tmp).map(|_| ()).map_err(|e| e.to_string());
        }
        let mut out = zip::ZipWriter::new(std::io::BufWriter::new(std::fs::File::create(&tmp).map_err(|e| e.to_string())?));
        let options = zip::write::SimpleFileOptions::default();
        for name in names.iter().filter(|n| !n.split('/').any(|part| part.starts_with('.'))) {
            let patch = patched.iter().find(|(n, _)| n == name).map(|(_, p)| p);
            // An older patch beside the whole file: the game takes the whole file.
            if name.strip_suffix(".bps").is_some_and(|n| patched.iter().any(|(p, _)| p == n)) {
                continue;
            }
            let bytes = match patch {
                Some(p) => p.clone(),
                None => std::fs::read(from.join(name)).map_err(|e| e.to_string())?,
            };
            let suffix = if patch.is_some() { ".bps" } else { "" };
            let bytes = match &called {
                Some(called) if name == "mod.ini" => game::ini_set(&ini_text(&bytes), "mod", "name", called).into_bytes(),
                _ => bytes,
            };
            out.start_file(format!("{}/{name}{suffix}", called.as_deref().unwrap_or(id)), options).map_err(|e| e.to_string())?;
            out.write_all(&bytes).map_err(|e| e.to_string())?;
        }
        out.finish().map_err(|e| e.to_string())?.flush().map_err(|e| e.to_string())
    };
    write().and_then(|()| std::fs::rename(&tmp, to).map_err(|e| e.to_string())).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        failed(e)
    })
}

// ---------- the mods that come with the game ----------
// The kit brings some mods: each game's in games/<config>/mods/<name>/ (the European IE2's
// TexteHD-en beside the French IE2's TexteHD), the main game's also in mods/ at the kit's top
// (older kits have only that one). They are all copied into the player's mods/ (one folder for
// every version, each mod saying its games in mod.ini) at each kit (a newer kit replaces them),
// enabled the first time the launcher plays a version they are made for (`seen`, in
// launcher.json: "<id>@<stem>"; a player who turns one off keeps it off), and they cannot be
// uninstalled. A bare "<id>" in `seen` was written by launchers up to 0.1.31, which enabled the
// mod in one version only: it counts as seen for every version.

/// The folders of the kit holding the mods of its games: `mods/` at its top, then
/// `games/<config>/mods/` of each game.
pub fn kit_mod_dirs(sdk: &Path) -> Vec<PathBuf> {
    let mut dirs = vec![sdk.join("mods")];
    let mut games: Vec<PathBuf> = std::fs::read_dir(sdk.join("games")).into_iter().flatten().flatten().map(|e| e.path().join("mods")).filter(|p| p.is_dir()).collect();
    games.sort();
    dirs.extend(games);
    dirs
}

/// The mods of the kit, by name, with their folder in the kit. The first folder giving a name
/// wins (the engine's tools/release.py refuses two games with a mod of the same name).
pub fn builtin_mods(kit_dirs: &[PathBuf]) -> Vec<(String, PathBuf)> {
    let mut out: Vec<(String, PathBuf)> = Vec::new();
    for dir in kit_dirs {
        let Ok(entries) = std::fs::read_dir(dir) else { continue };
        let mut found: Vec<(String, PathBuf)> = entries
            .flatten()
            .filter(|e| e.path().join("mod.ini").is_file())
            .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()))
            .filter(|(id, _)| !id.contains(',') && !id.starts_with('.'))
            .collect();
        found.sort();
        for (id, path) in found {
            if !out.iter().any(|(o, _)| o.eq_ignore_ascii_case(&id)) {
                out.push((id, path));
            }
        }
    }
    out.sort();
    out
}

/// The names of the kit's mods.
pub fn builtin_ids(kit_dirs: &[PathBuf]) -> Vec<String> {
    builtin_mods(kit_dirs).into_iter().map(|(id, _)| id).collect()
}

/// Serializes built-in mod synchronization so startup and launch calls never race on `.copy-*`.
static SYNC_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Returns true if two regular files have identical lengths and byte contents.
fn files_identical(a: &Path, b: &Path) -> bool {
    let (Ok(ma), Ok(mb)) = (std::fs::symlink_metadata(a), std::fs::symlink_metadata(b)) else {
        return false;
    };
    if !ma.is_file() || !mb.is_file() || ma.len() != mb.len() {
        return false;
    }
    let (Ok(mut fa), Ok(mut fb)) = (std::fs::File::open(a), std::fs::File::open(b)) else {
        return false;
    };
    let mut ba = [0u8; 64 * 1024];
    let mut bb = [0u8; 64 * 1024];
    loop {
        let Ok(na) = fa.read(&mut ba) else { return false };
        if na == 0 {
            let Ok(nb) = fb.read(&mut bb[..1]) else { return false };
            return nb == 0;
        }
        if fb.read_exact(&mut bb[..na]).is_err() || ba[..na] != bb[..na] {
            return false;
        }
    }
}

/// Returns true if `dst` already matches every non-symlink directory and file in `src` (no extra
/// files, no symlinks in `dst`, identical sizes and contents).
fn dirs_identical(src: &Path, dst: &Path) -> bool {
    let (Ok(ms), Ok(md)) = (std::fs::symlink_metadata(src), std::fs::symlink_metadata(dst)) else {
        return false;
    };
    if !ms.is_dir() || !md.is_dir() {
        return false;
    }
    let (Ok(rs), Ok(rd)) = (std::fs::read_dir(src), std::fs::read_dir(dst)) else {
        return false;
    };
    let mut src_entries: std::collections::BTreeMap<std::ffi::OsString, (std::fs::FileType, PathBuf)> = std::collections::BTreeMap::new();
    for entry in rs {
        let Ok(entry) = entry else { return false };
        let Ok(ft) = entry.file_type() else { return false };
        if ft.is_symlink() {
            continue;
        }
        if ft.is_dir() || ft.is_file() {
            src_entries.insert(entry.file_name(), (ft, entry.path()));
        }
    }
    let mut dst_count = 0usize;
    for entry in rd {
        let Ok(entry) = entry else { return false };
        let Ok(ft) = entry.file_type() else { return false };
        if ft.is_symlink() {
            return false;
        }
        let name = entry.file_name();
        let Some((src_ft, src_path)) = src_entries.get(&name) else {
            return false;
        };
        if src_ft.is_dir() != ft.is_dir() || src_ft.is_file() != ft.is_file() {
            return false;
        }
        if ft.is_dir() {
            if !dirs_identical(src_path, &entry.path()) {
                return false;
            }
        } else if !files_identical(src_path, &entry.path()) {
            return false;
        }
        dst_count += 1;
    }
    dst_count == src_entries.len()
}

/// The mods older kits brought and no kit does any more (« Texte HD », IE2, up to 0.1.64).
const RETIRED: [&str; 4] = ["TexteHD", "TexteHD-en", "TexteHD-it", "TexteHD-es"];

/// Once the kit no longer brings them, the retired mods it had copied into mods/ go to the
/// uninstalled ones and leave every version's list.
fn retire_builtin(root: &Path, builtin: &[(String, PathBuf)]) -> Result<(), String> {
    let mods = root.join("mods");
    // Said once: a player who puts one back from the uninstalled mods keeps it.
    let done = mods.join(".retired");
    if done.exists() || !mods.is_dir() || builtin.iter().any(|(id, _)| RETIRED.contains(&id.as_str())) {
        return Ok(());
    }
    let ours = |id: &str| read_mod_ini(&mods.join(id), false).and_then(|t| game::ini_get(&t, "mod", "author")).is_some_and(|a| a == "ie2-recomp");
    let gone: Vec<&str> = RETIRED.into_iter().filter(|id| ours(id)).collect();
    for id in &gone {
        set_aside(&mods, id)?;
    }
    for v in crate::cartridge::versions() {
        let ini = game::ini_of(root, v);
        let mut enabled = enabled_in(&ini);
        let before = enabled.len();
        enabled.retain(|e| !gone.contains(&e.as_str()));
        if enabled.len() != before {
            write_enabled_in(&ini, &enabled)?;
        }
    }
    let _ = std::fs::write(&done, b"");
    Ok(())
}

/// Copies the kit's mods into mods/ (only when files differ) and enables, for the version `v`,
/// the ones made for it that it never had; returns whether `seen` changed.
pub fn sync_builtin(root: &Path, kit_dirs: &[PathBuf], v: &crate::cartridge::Version, seen: &mut Vec<String>) -> Result<bool, String> {
    let _guard = SYNC_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut builtin = builtin_mods(kit_dirs);
    retire_builtin(root, &builtin)?;
    if crate::native_mods::platform_problem(crate::native_mods::platform()).is_some() {
        builtin.retain(|(_, path)| !contains_native_manifest(path, true));
    }
    if builtin.is_empty() {
        return Ok(false);
    }
    let mods = root.join("mods");
    std::fs::create_dir_all(&mods).map_err(|e| e.to_string())?;
    for (id, from) in &builtin {
        let target = mods.join(id);
        if dirs_identical(from, &target) {
            continue;
        }
        let tmp = mods.join(format!(".copy-{id}"));
        let backup = mods.join(format!(".old-{id}"));
        let _ = std::fs::remove_dir_all(&tmp);
        let _ = std::fs::remove_dir_all(&backup);
        if let Err(e) = copy_dir(from, &tmp) {
            let _ = std::fs::remove_dir_all(&tmp);
            return Err(fail("mods.copyFailed").detail(e).into());
        }
        let had_target = target.symlink_metadata().is_ok();
        if had_target {
            if target.symlink_metadata().is_ok_and(|m| m.file_type().is_symlink() || m.is_file()) {
                let _ = std::fs::remove_file(&target);
            } else if std::fs::rename(&target, &backup).is_err() {
                let _ = std::fs::remove_dir_all(&target);
            }
        }
        if let Err(e) = std::fs::rename(&tmp, &target) {
            let _ = std::fs::remove_dir_all(&tmp);
            if backup.exists() {
                let _ = std::fs::rename(&backup, &target);
            }
            return Err(fail("mods.copyFailed").detail(e).into());
        }
        let _ = std::fs::remove_dir_all(&backup);
    }
    let ini = game::ini_of(root, v);
    let mut enabled = enabled_in(&ini);
    let mut changed = false;
    for (id, from) in &builtin {
        let key = format!("{id}@{}", v.stem);
        if seen.contains(id) || seen.contains(&key) {
            continue;
        }
        let text = read_mod_ini(from, false).unwrap_or_default();
        let games: Vec<String> = codes(&game::ini_get(&text, "mod", "game").unwrap_or_default()).into_iter().map(String::from).collect();
        if !fits_game(&games, v) {
            continue;
        }
        if !enabled.contains(id) {
            enabled.push(id.clone());
        }
        seen.push(key);
        changed = true;
    }
    if changed {
        write_enabled_in(&ini, &enabled)?;
    }
    Ok(changed)
}

/// The mods set aside in `mods/.deleted/` (uninstalled, or replaced by a newer version) made for
/// the game played, by name. Their id is their name there.
pub fn list_deleted(root: &Path) -> Vec<ModInfo> {
    list_deleted_for(root, game::version())
}

/// Version-explicit [`list_deleted`] filtered for `v`.
pub fn list_deleted_for(root: &Path, v: &crate::cartridge::Version) -> Vec<ModInfo> {
    let bin = root.join("mods").join(".deleted");
    let mut out: Vec<ModInfo> = std::fs::read_dir(&bin)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let id = e.file_name().to_string_lossy().into_owned();
            let zip = is_zip(&id);
            if (!zip && !e.file_type().ok()?.is_dir()) || id.starts_with('.') {
                return None;
            }
            let text = read_mod_ini(&e.path(), zip)?;
            let get = |k: &str| game::ini_get(&text, "mod", k).unwrap_or_default();
            let native = if crate::native_mods::platform_problem(crate::native_mods::platform()).is_some() {
                native_metadata(&e.path(), zip, &id)
            } else { None };
            let games = games_of(&get("game"), native.as_ref());
            let name = Some(get("name")).filter(|n| !n.is_empty()).unwrap_or_else(|| first_name(&id).to_string());
            Some(ModInfo { name, version: get("version"), author: get("author"), description: get("description"), id, games, native, ..Default::default() })
        })
        .filter(|m| fits_game(&m.games, v))
        .collect();
    out.sort_by_key(|m| (sort_key(&m.name), m.id.clone()));
    out
}

/// The name a mod had before `set_aside` ("2-elite-pack" → "elite-pack").
fn first_name(id: &str) -> &str {
    match id.split_once('-') {
        Some((n, rest)) if !n.is_empty() && !rest.is_empty() && n.bytes().all(|c| c.is_ascii_digit()) => rest,
        _ => id,
    }
}

/// Puts a set-aside mod back in `mods/`, turned off, under its first name, or "<name>-2"…
/// ("<name>-2.zip") when it is taken: never over another mod. Returns its id.
pub fn restore(root: &Path, id: &str) -> Result<String, String> {
    restore_for(root, game::version(), id)
}

/// Version-explicit [`restore`] operating on `v`.
pub fn restore_for(root: &Path, v: &crate::cartridge::Version, id: &str) -> Result<String, String> {
    restore_for_platform(root, v, id, crate::native_mods::platform())
}

fn restore_for_platform(root: &Path, v: &crate::cartridge::Version, id: &str, os: &str) -> Result<String, String> {
    let mods = root.join("mods");
    if !valid_id(id) || !list_deleted_for(root, v).iter().any(|m| m.id == id) {
        return Err(fail("mods.notDeleted").with("id", id).into());
    }
    let first = first_name(id);
    let (stem, ext) = if is_zip(first) { (&first[..first.len() - 4], &first[first.len() - 4..]) } else { (first, "") };
    let from = mods.join(".deleted").join(id);
    let blocked = crate::native_mods::platform_problem(os).is_some() && contains_native_manifest(&from, from.is_dir());
    let enabled = if blocked { enabled_in(&game::ini_of(root, v)) } else { Vec::new() };
    let name = (1..).map(|n| if n == 1 { first.to_string() } else { format!("{stem}-{n}{ext}") })
        .find(|n| !mods.join(n).exists() && !enabled.contains(n)).unwrap();
    std::fs::rename(from, mods.join(&name)).map_err(|e| fail("mods.restoreFailed").with("id", id).detail(e))?;
    Ok(name)
}

pub fn uninstall(root: &Path, id: &str) -> Result<(), String> {
    uninstall_for(root, game::version(), id)
}

/// Version-explicit [`uninstall`] operating on `v`'s INI file.
pub fn uninstall_for(root: &Path, v: &crate::cartridge::Version, id: &str) -> Result<(), String> {
    if !valid_id(id) || !root.join("mods").join(id).exists() {
        return Err(fail("mods.notInFolder").with("id", id).into());
    }
    set_aside(&root.join("mods"), id)?;
    let ini = game::ini_of(root, v);
    let mut enabled = enabled_in(&ini);
    enabled.retain(|e| e != id);
    write_enabled_in(&ini, &enabled)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::code_of;
    use std::io::Write;

    /// A kit as tools/release.py lays it out: the main game's mods at the top and in
    /// games/ie2fr/mods, the European IE2's in games/ie2en/mods.
    fn kit_with_two_games(r: &Path) -> std::path::PathBuf {
        let kit = r.join("sdk");
        for dir in [kit.join("mods/TexteHD"), kit.join("games/ie2fr/mods/TexteHD")] {
            std::fs::create_dir_all(dir.join("hd")).unwrap();
            std::fs::write(dir.join("mod.ini"), "[mod]\nname = Texte HD (police au choix)\nversion = 1.1\ngame = BEEF, BEBF\n").unwrap();
            std::fs::write(dir.join("hd/fonts.json"), "{}").unwrap();
        }
        let en = kit.join("games/ie2en/mods/TexteHD-en");
        std::fs::create_dir_all(en.join("hd")).unwrap();
        std::fs::write(en.join("mod.ini"), "[mod]\nname = HD text (choose a font)\nversion = 1.1\ngame = BEEP, BEBP\n").unwrap();
        std::fs::write(en.join("hd/fonts.json"), "{}").unwrap();
        std::fs::create_dir_all(kit.join("games/ie1")).unwrap();  // a game without mods
        kit
    }

    fn version(code: &str) -> &'static crate::cartridge::Version {
        crate::cartridge::version_of(code).unwrap()
    }

    fn enabled_of(r: &Path, code: &str) -> Vec<String> {
        enabled_in(&game::ini_of(r, version(code)))
    }

    #[test]
    fn builtin_mods_copied_and_enabled_once() {
        let r = root("builtin");
        let kit = kit_with_two_games(&r);
        let dirs = kit_mod_dirs(&kit);
        assert_eq!(builtin_ids(&dirs), vec!["TexteHD".to_string(), "TexteHD-en".to_string()]);
        let mut seen = Vec::new();
        assert!(sync_builtin(&r, &dirs, version("BEEF"), &mut seen).unwrap());
        // Every game's mods are copied, each enabled only for the versions it is made for.
        assert!(r.join("mods/TexteHD/hd/fonts.json").is_file());
        assert!(r.join("mods/TexteHD-en/hd/fonts.json").is_file());
        assert_eq!(enabled_of(&r, "BEEF"), vec!["TexteHD".to_string()]);
        assert!(sync_builtin(&r, &dirs, version("BEEP"), &mut seen).unwrap());
        assert_eq!(enabled_of(&r, "BEEP"), vec!["TexteHD-en".to_string()]);
        assert!(sync_builtin(&r, &dirs, version("BEBF"), &mut seen).unwrap());
        assert_eq!(enabled_of(&r, "BEBF"), vec!["TexteHD".to_string()]);
        // IE1 has no built-in mod: nothing enabled there.
        assert!(!sync_builtin(&r, &dirs, version("YEEF"), &mut seen).unwrap());
        assert!(enabled_of(&r, "YEEF").is_empty());
        assert_eq!(seen, vec!["TexteHD@ie2firestorm", "TexteHD-en@ie2firestorm-en", "TexteHD@ie2blizzard"]);
        // Turned off by the player: it stays off at the next kit.
        std::fs::write(game::ini_of(&r, version("BEEP")), "[mods]\nenabled =\n").unwrap();
        assert!(!sync_builtin(&r, &dirs, version("BEEP"), &mut seen).unwrap());
        assert!(enabled_of(&r, "BEEP").is_empty());
        std::fs::remove_dir_all(&r).unwrap();
    }

    #[test]
    fn mods_no_kit_brings_any_more_are_set_aside_once() {
        let r = root("retired");
        let none: Vec<PathBuf> = Vec::new();
        for (id, author) in [("TexteHD", "ie2-recomp"), ("TexteHD-en", "Somebody"), ("Mine", "ie2-recomp")] {
            std::fs::create_dir_all(r.join("mods").join(id)).unwrap();
            std::fs::write(r.join("mods").join(id).join("mod.ini"), format!("[mod]\nname = {id}\nauthor = {author}\ngame = BEEF, BEBF\n")).unwrap();
        }
        write_enabled_in(&game::ini_of(&r, version("BEEF")), &["TexteHD".into(), "Mine".into()]).unwrap();
        write_enabled_in(&game::ini_of(&r, version("BEBF")), &["TexteHD".into()]).unwrap();
        // A kit that still has it changes nothing.
        let kit = r.join("kit/mods/TexteHD");
        copy_dir(&r.join("mods/TexteHD"), &kit).unwrap();
        retire_builtin(&r, &builtin_mods(&[r.join("kit/mods")])).unwrap();
        assert!(r.join("mods/TexteHD").is_dir());

        assert!(!sync_builtin(&r, &none, version("BEEF"), &mut Vec::new()).unwrap());
        assert!(!r.join("mods/TexteHD").exists() && r.join("mods/.deleted/TexteHD/mod.ini").is_file());
        assert!(r.join("mods/TexteHD-en").is_dir() && r.join("mods/Mine").is_dir());
        assert_eq!(enabled_of(&r, "BEEF"), vec!["Mine".to_string()]);
        assert!(enabled_of(&r, "BEBF").is_empty());
        // Put back by the player: it stays.
        std::fs::rename(r.join("mods/.deleted/TexteHD"), r.join("mods/TexteHD")).unwrap();
        sync_builtin(&r, &none, version("BEEF"), &mut Vec::new()).unwrap();
        assert!(r.join("mods/TexteHD").is_dir());
    }

    #[test]
    fn builtin_mods_seen_by_older_launchers_stay_as_they_are() {
        let r = root("builtin-old");
        let kit = kit_with_two_games(&r);
        let dirs = kit_mod_dirs(&kit);
        // Launcher 0.1.31 enabled TexteHD once, in one version, and the player turned it off.
        let mut seen = vec!["TexteHD".to_string()];
        assert!(sync_builtin(&r, &dirs, version("BEBF"), &mut seen).is_ok());
        assert!(enabled_of(&r, "BEBF").is_empty());
        // The European mod is new to it: enabled.
        assert!(sync_builtin(&r, &dirs, version("BEBP"), &mut seen).unwrap());
        assert_eq!(enabled_of(&r, "BEBP"), vec!["TexteHD-en".to_string()]);
        std::fs::remove_dir_all(&r).unwrap();
    }

    #[test]
    fn older_kit_with_only_the_top_mods() {
        let r = root("builtin-top");
        let kit = r.join("sdk");
        std::fs::create_dir_all(kit.join("mods/TexteHD")).unwrap();
        std::fs::write(kit.join("mods/TexteHD/mod.ini"), "[mod]\nname = Texte HD\ngame = BEEF, BEBF\n").unwrap();
        let dirs = kit_mod_dirs(&kit);
        assert_eq!(builtin_ids(&dirs), vec!["TexteHD".to_string()]);
        let mut seen = Vec::new();
        assert!(sync_builtin(&r, &dirs, version("BEEF"), &mut seen).unwrap());
        assert_eq!(enabled_of(&r, "BEEF"), vec!["TexteHD".to_string()]);
        std::fs::remove_dir_all(&r).unwrap();
    }

    #[test]
    fn native_mods_listed_checked_and_refused() {
        let r = root("native");
        let os = crate::native_mods::platform();
        let ini = "[mod]\nname = Native\nversion = 1.0\ngame = YEEF\n";
        folder_mod(&r, "base", ini);
        std::fs::write(r.join("mods/base/mod.json"), format!(r#"{{"id":"base","version":"1.0","api_version":1,"library":{{"{os}":"native/base.bin"}},"hooks":["FS_OpenFileEx"]}}"#)).unwrap();
        std::fs::create_dir_all(r.join("mods/base/native")).unwrap();
        std::fs::write(r.join("mods/base/native/base.bin"), b"lib").unwrap();
        folder_mod(&r, "needs", ini);
        std::fs::write(r.join("mods/needs/mod.json"), format!(r#"{{"id":"needs","api_version":1,"library":{{"{os}":"native/x.bin"}},"dependencies":[{{"id":"base","version":"1.0"}}]}}"#)).unwrap();
        let v = version("YEEF");
        let list = list_for(&r, v);
        let base = list.iter().find(|m| m.id == "base").unwrap().native.clone().unwrap();
        assert_eq!(base.problem, None);
        assert_eq!(base.hooks[0].targets, vec!["FS_OpenFileEx".to_string()]);
        let needs = list.iter().find(|m| m.id == "needs").unwrap().native.clone().unwrap();
        assert_eq!(needs.problem.as_deref(), Some("libraryMissing"));
        assert_eq!(needs.dependencies[0].state, "disabled");
        // The library of this OS is missing: it cannot be enabled.
        let e = set_enabled_for(&r, v, "needs", true).unwrap_err();
        assert_eq!(code_of(&e).as_deref(), Some("mods.nativeBlocked"));
        set_enabled_for(&r, v, "base", true).unwrap();
        assert_eq!(list_for(&r, v).iter().find(|m| m.id == "needs").unwrap().native.as_ref().unwrap().dependencies[0].state, "ok");
        // A mod made for a newer game than the kit.
        assert_eq!(native_problem(&r, v, "base", Some(0)).as_deref(), Some("kitTooOld"));
        assert_eq!(native_problem(&r, v, "base", Some(1)), None);
        // No `game` in mod.ini: the cartridges of mod.json, or every DS game when it names none.
        folder_mod(&r, "any", "[mod]\nname = Any\ngame =\n");
        std::fs::write(r.join("mods/any/mod.json"), r#"{"id":"any","api_version":1,"games":[]}"#).unwrap();
        folder_mod(&r, "ie1-only", "[mod]\nname = IE1 only\n");
        std::fs::write(r.join("mods/ie1-only/mod.json"), r#"{"id":"ie1-only","api_version":1,"games":["YEEF"]}"#).unwrap();
        let shown = |code: &str| list_for(&r, version(code)).into_iter().map(|m| m.id).filter(|id| ["any", "ie1-only"].contains(&id.as_str())).collect::<Vec<_>>();
        assert_eq!(shown("YEEF"), ["any", "ie1-only"]);
        assert_eq!(shown("BEEF"), ["any"]);
        assert!(shown("AXGP").is_empty(), "the 3DS engine has no native mods");
        // Shared as a .zip, a native mod is unpacked, so it runs; the copy in place is replaced by it.
        let z = r.join("Shared Mod.zip");
        let mut w = zip::ZipWriter::new(std::fs::File::create(&z).unwrap());
        for (name, text) in [("m/mod.ini", "[mod]\nname = Shared\n".to_string()), ("m/mod.json", format!(r#"{{"id":"shared","api_version":1,"games":["YEEF"],"library":{{"{os}":"native/s.bin"}}}}"#)), ("m/native/s.bin", "lib".to_string())] {
            w.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            w.write_all(text.as_bytes()).unwrap();
        }
        w.finish().unwrap();
        assert_eq!(install_for(&r, v, &z).unwrap().id, "Shared Mod");
        assert!(r.join("mods/Shared Mod/native/s.bin").is_file());
        set_enabled_for(&r, v, "Shared Mod", true).unwrap();
        std::fs::remove_dir_all(&r).unwrap();
    }

    #[test]
    fn android_rejects_code_import_before_destination_or_existing_mod_changes() {
        let r = root("android-native-import");
        let v = version("YEEF");
        folder_mod(&r, "existing", "[mod]\nname = Existing data\ngame = YEEF\n");
        let old_ini = std::fs::read(r.join("mods/existing/mod.ini")).unwrap();
        let source = r.join("incoming/existing");
        std::fs::create_dir_all(&source).unwrap();
        std::fs::write(source.join("mod.ini"), "[mod]\nname = Incoming\ngame = YEEF\n").unwrap();
        // A broken mod.json is still a native manifest, not a data-only mod.
        std::fs::write(source.join("mod.json"), "broken manifest").unwrap();
        let e = install_for_platform(&r, v, &source, "android").unwrap_err();
        assert_eq!(code_of(&e).as_deref(), Some("mods.nativeBlocked"));
        assert!(e.contains("androidUnsupported"));
        assert_eq!(std::fs::read(r.join("mods/existing/mod.ini")).unwrap(), old_ini);
        assert!(!r.join("mods/.copy").exists());
        assert!(!r.join("mods/.deleted").exists());
        assert!(source.join("mod.json").is_file());
        let archive = r.join("wrapped.zip");
        let mut w = zip::ZipWriter::new(std::fs::File::create(&archive).unwrap());
        for (name, text) in [("outer/inner/mod.ini", "[mod]\nname = Wrapped\ngame = YEEF\n"), ("outer/inner/mod.json", "{}") ] {
            w.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            w.write_all(text.as_bytes()).unwrap();
        }
        w.finish().unwrap();
        assert!(contains_native_manifest(&archive, false));
        assert_eq!(code_of(&install_for_platform(&r, v, &archive, "android").unwrap_err()).as_deref(), Some("mods.nativeBlocked"));
        assert!(!r.join("mods/wrapped").exists());
        // Data-only folders remain importable; no actual game assets involved.
        let data = r.join("incoming/data");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(data.join("mod.ini"), "[mod]\nname = Data\ngame = YEEF\n").unwrap();
        assert_eq!(install_for_platform(&r, v, &data, "android").unwrap().id, "data");
        assert!(r.join("mods/data/mod.ini").is_file());
        std::fs::remove_dir_all(&r).unwrap();
    }

    #[test]
    fn android_code_cannot_enable_via_switch_or_translation_and_restore_is_off() {
        let r = root("android-native-enable");
        let v = version("YEEF");
        folder_mod(&r, "code", "[mod]\nname = Code\ngame = YEEF\ntype = translation\nlanguage = en\n");
        std::fs::write(r.join("mods/code/mod.json"), r#"{"id":"demo","api_version":1,"library":{"android":"native/demo.so"}}"#).unwrap();
        folder_mod(&r, "data", "[mod]\nname = Data\ngame = YEEF\ntype = translation\nlanguage = fr\n");
        let ini = game::ini_of(&r, v);
        write_enabled_in(&ini, &["data".into()]).unwrap();
        for err in [set_enabled_for_platform(&r, v, "code", true, "android").unwrap_err(), set_translation_for_platform(&r, v, Some("code"), "android").unwrap_err()] {
            assert_eq!(code_of(&err).as_deref(), Some("mods.nativeBlocked"));
            assert!(err.contains("androidUnsupported"));
        }
        assert_eq!(enabled_in(&ini), ["data"]);
        // An existing enabled record can be disabled. Its files remain.
        write_enabled_in(&ini, &["data".into(), "code".into()]).unwrap();
        set_enabled_for_platform(&r, v, "code", false, "android").unwrap();
        assert_eq!(enabled_in(&ini), ["data"]);
        assert!(r.join("mods/code/mod.json").is_file());
        set_translation_for_platform(&r, v, Some("data"), "android").unwrap();
        assert_eq!(enabled_in(&ini), ["data"]);
        uninstall_for(&r, v, "code").unwrap(); // synthetic fixture only
        let deleted = list_deleted_for(&r, v).into_iter().find(|m| m.name == "Code").unwrap();
        write_enabled_in(&ini, &["data".into(), "code".into()]).unwrap(); // stale older setting
        let restored = restore_for_platform(&r, v, &deleted.id, "android").unwrap();
        assert_ne!(restored, "code");
        assert!(r.join("mods").join(&restored).join("mod.json").is_file());
        assert!(!list_for(&r, v).into_iter().find(|m| m.id == restored).unwrap().enabled);
        assert_eq!(enabled_in(&ini), ["data", "code"]);
        std::fs::remove_dir_all(&r).unwrap();
    }

    fn root(name: &str) -> std::path::PathBuf {
        let r = std::env::temp_dir().join(format!("ie2-mods-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&r);
        std::fs::create_dir_all(r.join("mods")).unwrap();
        r
    }

    fn folder_mod(root: &Path, id: &str, ini: &str) {
        std::fs::create_dir_all(root.join("mods").join(id)).unwrap();
        std::fs::write(root.join("mods").join(id).join("mod.ini"), ini).unwrap();
    }

    fn zip_mod(root: &Path, id: &str, inner: &str, ini: &str) {
        let mut z = zip::ZipWriter::new(std::fs::File::create(root.join("mods").join(id)).unwrap());
        z.start_file(inner, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(ini.as_bytes()).unwrap();
        z.finish().unwrap();
    }

    #[test]
    fn list_mods() {
        let r = root("list");
        folder_mod(&r, "elite-pack", "[mod]\nname = Élite pack\nversion = 1.2\nauthor = Community\ndescription = More pitch.\n");
        zip_mod(&r, "font-hd.zip", "font-hd/mod.ini", "[mod]\nname = Font HD\nversion = 0.4\n");
        folder_mod(&r, "no-name", "[mod]\nversion = 1\n");
        std::fs::create_dir_all(r.join("mods").join("not-a-mod")).unwrap();
        std::fs::write(r.join("ie2firestorm.ini"), "[mods]\nenabled = font-hd.zip, absent\n").unwrap();
        let l = list(&r);
        std::fs::remove_dir_all(&r).unwrap();
        let ids: Vec<&str> = l.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["font-hd.zip", "elite-pack", "no-name"]);
        assert!(l[0].enabled && !l[1].enabled);
        assert_eq!((l[0].name.as_str(), l[0].version.as_str()), ("Font HD", "0.4"));
        assert_eq!((l[1].author.as_str(), l[1].description.as_str()), ("Community", "More pitch."));
        assert_eq!(l[2].name, "no-name");
    }

    #[test]
    fn one_translation_at_a_time() {
        let r = root("translation");
        folder_mod(&r, "english", "[mod]\nname = English\ntype = translation\nlanguage = en\n");
        folder_mod(&r, "espanol", "[mod]\nname = Español\ntype = translation\nlanguage = es\n");
        folder_mod(&r, "hd", "[mod]\nname = HD\n");
        std::fs::write(r.join("ie2firestorm.ini"), "[mods]\nenabled = hd,espanol\n").unwrap();
        assert_eq!(list(&r).iter().find(|m| m.id == "english").unwrap().language, "en");
        assert_eq!(list(&r).iter().find(|m| m.id == "hd").unwrap().language, "");
        set_translation(&r, Some("english")).unwrap();
        assert_eq!(enabled_list(&r), ["hd", "english"]);
        set_translation(&r, None).unwrap();
        assert_eq!(enabled_list(&r), ["hd"]);
        assert!(set_translation(&r, Some("hd")).is_err());
        std::fs::remove_dir_all(&r).unwrap();
    }

    #[test]
    fn enable_and_disable() {
        let r = root("enable");
        folder_mod(&r, "a", "[mod]\nname = A\n");
        zip_mod(&r, "b.zip", "mod.ini", "[mod]\nname = B\n");
        std::fs::write(r.join("ie2firestorm.ini"), "[game]\nsave = x.sav\n\n[mods]\nenabled =\n").unwrap();
        set_enabled(&r, "b.zip", true).unwrap();
        set_enabled(&r, "a", true).unwrap();
        assert_eq!(enabled_list(&r), ["b.zip", "a"]);
        set_enabled(&r, "b.zip", false).unwrap();
        assert_eq!(enabled_list(&r), ["a"]);
        assert!(set_enabled(&r, "unknown", true).is_err());
        let ini = std::fs::read_to_string(r.join("ie2firestorm.ini")).unwrap();
        std::fs::remove_dir_all(&r).unwrap();
        assert!(ini.contains("save = x.sav"));
    }

    /// Two enabled mods replacing the same file: each says so, and the later one wins; the order
    /// can be changed.
    #[test]
    fn conflicts_and_order() {
        let r = root("conflicts");
        folder_mod(&r, "a", "[mod]\nname = A\n");
        std::fs::create_dir_all(r.join("mods/a/files/data_iz/logic")).unwrap();
        std::fs::write(r.join("mods/a/files/data_iz/logic/Unit.dat"), b"x").unwrap();
        std::fs::write(r.join("mods/a/files/data_iz/logic/only-a.dat"), b"x").unwrap();
        std::fs::create_dir_all(r.join("mods/a/overlays")).unwrap();
        std::fs::write(r.join("mods/a/overlays/ov012.bin"), b"x").unwrap();
        std::fs::write(r.join("mods/a/readme.txt"), b"x").unwrap();
        let mut z = zip::ZipWriter::new(std::fs::File::create(r.join("mods/b.zip")).unwrap());
        for (name, data) in [("b/mod.ini", "[mod]\nname = B\n"), ("b/files/data_iz/logic/unit.dat.bps", "p"), ("b/overlays/ov012.bin.bps", "p"), ("b/readme.txt", "x")] {
            z.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(data.as_bytes()).unwrap();
        }
        z.finish().unwrap();
        folder_mod(&r, "c", "[mod]\nname = C\n");
        std::fs::create_dir_all(r.join("mods/c/files/data_iz/logic")).unwrap();
        std::fs::write(r.join("mods/c/files/data_iz/logic/unit.dat"), b"x").unwrap();
        assert_eq!(replaced(&r.join("mods/b.zip"), true).into_iter().collect::<Vec<_>>(), ["data_iz/logic/unit.dat", "overlays/ov012.bin"]);
        std::fs::write(r.join("ie2firestorm.ini"), "[mods]\nenabled = a,b.zip\n").unwrap();
        let l = list(&r);
        let get = |id: &str| l.iter().find(|m| m.id == id).unwrap();
        assert_eq!(get("a").conflicts, [Conflict { id: "b.zip".into(), name: "B".into(), files: vec!["data_iz/logic/unit.dat".into(), "overlays/ov012.bin".into()], count: 2, wins: false }]);
        assert!(get("b.zip").conflicts[0].wins);
        assert!(get("c").conflicts.is_empty(), "a mod turned off is not in conflict");
        move_enabled(&r, "b.zip", -1).unwrap();
        assert_eq!(enabled_list(&r), ["b.zip", "a"]);
        move_enabled(&r, "b.zip", -1).unwrap();
        assert_eq!(enabled_list(&r), ["b.zip", "a"]);
        assert!(list(&r).iter().find(|m| m.id == "a").unwrap().conflicts[0].wins);
        assert_eq!(code_of(&move_enabled(&r, "c", 1).unwrap_err()).as_deref(), Some("mods.notEnabled"));
        std::fs::remove_dir_all(&r).unwrap();
    }

    /// Two `data.json` only get in each other's way on the same field, text or entry.
    #[test]
    fn conflicts_inside_data_json() {
        let r = root("data-json");
        let table = |row: &str, field: &str| format!(r#"{{"format": 2, "tables": {{"data_iz/logic/@/command.dat": {{"size": 28, "rows": {{"{row}": {{"set": {{"{field}": 1}}}}}}}}}}}}"#);
        for (id, row, field) in [("a", "344", "0x04:u16"), ("c", "344", "0x06"), ("d", "345", "0x04:u16")] {
            folder_mod(&r, id, "[mod]\nname = x\n");
            std::fs::write(r.join("mods").join(id).join("data.json"), table(row, field)).unwrap();
        }
        zip_of(&r.join("mods/b.zip"), &[("b/mod.ini", "[mod]\nname = B\n"), ("b/data.json", &table("0x158", "4:u16").replace("/@/", "/FR/"))]);
        std::fs::write(r.join("ie2firestorm.ini"), "[mods]\nenabled = a,b.zip,c,d\n").unwrap();
        let l = list(&r);
        let get = |id: &str| l.iter().find(|m| m.id == id).unwrap();
        assert_eq!(get("a").conflicts, [Conflict { id: "b.zip".into(), name: "B".into(), files: vec!["data_iz/logic/@/command.dat (row 344 0x04)".into()], count: 1, wins: false }]);
        assert!(get("c").conflicts.is_empty() && get("d").conflicts.is_empty());
        assert!(l.iter().all(|m| m.off_online), "a data.json changes the game");
        std::fs::remove_dir_all(&r).unwrap();
    }

    /// The .zip to share holds patches in place of the game's files, and installs again.
    /// Inazuma Eleven 3: two mods made here that change the same table are only in conflict on the same rows.
    #[test]
    fn conflicts_on_the_rows_of_ie3_tables() {
        let r = root("conflicts-ie3");
        let (team, stat) = ("fr/inazuma3_ogre/data_iz/logic/team.pkb", "fr/inazuma3_ogre/data_iz/logic/unitstat.dat");
        for (id, rows) in [("a", vec![(team, vec![1, 2]), (stat, vec![7])]), ("b", vec![(team, vec![2, 3]), (stat, vec![8])]), ("c", vec![])] {
            let dir = r.join("mods").join(id);
            for file in [team, stat] {
                let path = dir.join("include").join(file);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, id).unwrap();
            }
            std::fs::write(dir.join("mod.ini"), "[mod]\ngame = AXGP\n").unwrap();
            write_rows(&dir, &rows.into_iter().map(|(f, n)| (f.to_string(), n.into_iter().collect())).collect()).unwrap();
        }
        let ogre = version("AXGP");
        set_enabled_for(&r, ogre, "a", true).unwrap();
        set_enabled_for(&r, ogre, "b", true).unwrap();
        let conflicts = || list_for(&r, ogre).into_iter().find(|m| m.id == "b").unwrap().conflicts;
        let found = conflicts();
        assert_eq!((found.len(), found[0].count, found[0].wins), (1, 1, true));
        assert_eq!(found[0].files, [format!("include/{team} (row 2)")]);
        set_enabled_for(&r, ogre, "c", true).unwrap(); // a mod that does not say its rows
        assert_eq!(conflicts()[1].files, [format!("include/{team}"), format!("include/{stat}")]);
        std::fs::remove_dir_all(&r).unwrap();
    }

    #[test]
    fn export_holds_no_file_of_the_game() {
        let r = root("export");
        folder_mod(&r, "mine", "[mod]\nname = Mine\n");
        let game = vec![7u8; 5000];
        let mut changed = game.clone();
        changed[9] = 8;
        std::fs::create_dir_all(r.join("mods/mine/files/data_iz")).unwrap();
        std::fs::write(r.join("mods/mine/files/data_iz/x.dat"), &changed).unwrap();
        std::fs::write(r.join("mods/mine/files/data_iz/x.dat.bps"), b"old").unwrap();
        std::fs::write(r.join("mods/mine/data.json"), b"{}").unwrap();
        std::fs::write(r.join("mods/mine/.notes"), b"private").unwrap();
        let to = r.join("Mine.zip");
        export(&r, "mine", &to, |p| (p == "data_iz/x.dat").then(|| game.clone())).unwrap();
        let mut z = zip::ZipArchive::new(std::fs::File::open(&to).unwrap()).unwrap();
        let mut names: Vec<String> = z.file_names().map(String::from).collect();
        names.sort();
        assert_eq!(names, ["mine/data.json", "mine/files/data_iz/x.dat.bps", "mine/mod.ini"]);
        let mut patch = Vec::new();
        z.by_name("mine/files/data_iz/x.dat.bps").unwrap().read_to_end(&mut patch).unwrap();
        assert!(patch.len() < 100);
        assert_eq!(crate::editor::bps_apply(&patch, &game).unwrap(), changed);
        // A file the cartridge does not have, or an overlay, cannot be a patch: nothing is written.
        assert_eq!(code_of(&export(&r, "mine", &r.join("no.zip"), |_| None).unwrap_err()).as_deref(), Some("mods.exportWhole"));
        assert!(!r.join("no.zip").exists() && !r.join("no.zip.part").exists());
        // It installs again (in place of the first one: same name), and a .zip exports as it is.
        assert_eq!(install(&r, &to).unwrap().name, "Mine");
        export(&r, "Mine.zip", &r.join("again.zip"), |_| None).unwrap();
        assert_eq!(code_of(&export(&r, "../x", &to, |_| None).unwrap_err()).as_deref(), Some("mods.notInFolder"));
        std::fs::remove_dir_all(&r).unwrap();
    }

    /// Every change undone, the editor's mod goes; a file the player put in it stays.
    #[test]
    fn an_editor_mod_with_no_change_goes() {
        let r = root("editor-empty");
        let v = game::version();
        let make = || {
            folder_mod(&r, "editor", "[mod]\nname = Editor\n");
            std::fs::write(r.join("mods/editor/editor.json"), "{}").unwrap();
            std::fs::create_dir_all(r.join("mods/editor/files/data_iz")).unwrap();
        };
        make();
        editor_saved(&r, v, "editor", 1).unwrap();
        assert_eq!(enabled_list(&r), ["editor"]);
        editor_saved(&r, v, "editor", 0).unwrap();
        assert!(enabled_list(&r).is_empty() && !r.join("mods/editor").exists());
        make();
        std::fs::write(r.join("mods/editor/files/data_iz/mine.bps"), "x").unwrap();
        editor_saved(&r, v, "editor", 0).unwrap();
        assert!(r.join("mods/editor/files/data_iz/mine.bps").is_file());
        std::fs::remove_dir_all(&r).unwrap();
    }

    /// Someone else's editor mod is added beside the player's own changes, under the name given to its .zip.
    #[test]
    fn a_shared_editor_mod_leaves_my_own() {
        let r = root("shared-editor");
        let me = r.join("me");
        for (at, what) in [(&r, "theirs"), (&me, "mine")] {
            folder_mod(at, "editor", "[mod]\nname = Editor\nversion = 1\n");
            std::fs::write(at.join("mods/editor/editor.json"), what).unwrap();
        }
        set_enabled(&me, "editor", true).unwrap();
        let mine = || std::fs::read_to_string(me.join("mods/editor/editor.json")).unwrap();

        export(&r, "editor", &r.join("Flash team.zip"), |_| None).unwrap();
        let a = install(&me, &r.join("Flash team.zip")).unwrap();
        assert_eq!((a.id.as_str(), a.name.as_str(), a.replaced), ("Flash team.zip", "Flash team", false));
        // Left under its own name, or given as a folder.
        export(&r, "editor", &r.join("editor.zip"), |_| None).unwrap();
        let b = install(&me, &r.join("editor.zip")).unwrap();
        assert_eq!((b.id.as_str(), b.name.as_str(), b.replaced), ("editor.zip", "Editor", false));
        let c = install(&me, &r.join("mods/editor")).unwrap();
        assert_eq!((c.id.as_str(), c.replaced), ("shared-editor", true)); // in place of editor.zip
        assert_eq!(mine(), "mine");
        // IE3's .zip, unpacked: never this player's own mod, whatever its letters; refused, it replaces nothing.
        let ie3 = crate::cartridge::version_of("AXGP").unwrap();
        folder_mod(&me, "editor-ie3ogre", "[mod]\nname = Editor\ngame = AXGP\n");
        std::fs::write(me.join("mods/editor-ie3ogre/editor.json"), "mine").unwrap();
        folder_mod(&r, "editor-ie3ogre", "[mod]\nname = Editor\ngame = AXGP\n");
        std::fs::write(r.join("mods/editor-ie3ogre/editor.json"), "theirs").unwrap();
        std::fs::create_dir_all(r.join("mods/editor-ie3ogre/include")).unwrap();
        std::fs::write(r.join("mods/editor-ie3ogre/include/unitbase.dat"), "the game's").unwrap();
        let zip = r.join("Editor-ie3ogre.zip");
        export(&r, "editor-ie3ogre", &zip, |_| None).unwrap();
        assert!(install_for_with(&me, ie3, &zip, |dir, name| {
            assert!(holds_only_values(dir) && name == "Editor");
            Err("no".into())
        }).is_err());
        assert!(!me.join("mods/shared-Editor-ie3ogre").exists() && !me.join("mods/.copy").exists());
        assert_eq!(install_for(&me, ie3, &zip).unwrap().id, "shared-Editor-ie3ogre");
        assert_eq!(std::fs::read_to_string(me.join("mods/editor-ie3ogre/editor.json")).unwrap(), "mine");
        assert!(enabled_list(&me).contains(&"editor".to_string()));
        std::fs::remove_dir_all(&r).unwrap();
    }

    /// Two translations that both change the main program's texts (`arm9.bin.bps`): the game uses the
    /// later one, whole. The file only counts at the mod's root.
    #[test]
    fn main_program_conflict() {
        let r = root("main-program");
        folder_mod(&r, "a", "[mod]\nname = A\n");
        std::fs::write(r.join("mods/a/ARM9.bin.bps"), b"p").unwrap();
        let mut z = zip::ZipWriter::new(std::fs::File::create(r.join("mods/b.zip")).unwrap());
        for name in ["b/mod.ini", "b/arm9.bin.bps", "b/notes/arm9.bin.bps"] {
            z.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(b"[mod]\nname = B\n").unwrap();
        }
        z.finish().unwrap();
        assert_eq!(replaced(&r.join("mods/b.zip"), true).into_iter().collect::<Vec<_>>(), ["arm9.bin"]);
        std::fs::write(r.join("ie2firestorm.ini"), "[mods]\nenabled = a,b.zip\n").unwrap();
        let l = list(&r);
        let a = l.iter().find(|m| m.id == "a").unwrap();
        assert_eq!(a.conflicts, [Conflict { id: "b.zip".into(), name: "B".into(), files: vec!["arm9.bin".into()], count: 1, wins: false }]);
        std::fs::remove_dir_all(&r).unwrap();
    }

    #[test]
    fn restore_uninstalled() {
        let r = root("restore");
        folder_mod(&r, "hd", "[mod]\nname = HD\nversion = 1\n");
        folder_mod(&r, "ie1-only", "[mod]\nname = IE1\ngame = YEEF\n");
        uninstall(&r, "hd").unwrap();
        uninstall(&r, "ie1-only").unwrap();
        folder_mod(&r, "hd", "[mod]\nname = HD\nversion = 2\n");
        uninstall(&r, "hd").unwrap();
        let ids: Vec<String> = list_deleted(&r).into_iter().map(|m| m.id).collect();
        assert_eq!(ids, ["1-hd", "hd"], "IE1's mod is not listed under IE2");
        assert_eq!(restore(&r, "1-hd").unwrap(), "hd");
        assert_eq!(list(&r)[0].version, "2");
        assert!(!list(&r)[0].enabled);
        assert_eq!(restore(&r, "hd").unwrap(), "hd-2");
        assert_eq!(list(&r).len(), 2);
        assert_eq!(code_of(&restore(&r, "ie1-only").unwrap_err()).as_deref(), Some("mods.notDeleted"));
        std::fs::remove_dir_all(&r).unwrap();
    }

    #[test]
    fn versions_and_names() {
        assert!(newer_version("1.10", "1.9"));
        assert!(!newer_version("1.0", "1"));
        assert!(newer_version("2.0b", "2.0a"));
        assert_eq!(folder_name("5421 - My mod, v2"), "My mod- v2");
    }

    #[test]
    fn mods_for_each_version() {
        assert!(fits_ie2(""));
        assert!(fits_ie2("BEEF"));
        assert!(fits_ie2("BEBF"));
        assert!(fits_ie2("BEEF, BEBF"));
        assert!(fits_ie2("BEBF;BOEJ"));
        assert!(!fits_ie2("BOEJ"));
        let r = root("games");
        folder_mod(&r, "both", "[mod]\nname = Both\ngame = BEEF, BEBF\n");
        folder_mod(&r, "any", "[mod]\nname = Any\n");
        let l = list(&r);
        assert_eq!(l.iter().find(|m| m.id == "both").unwrap().games, ["BEEF", "BEBF"]);
        assert!(l.iter().find(|m| m.id == "any").unwrap().games.is_empty());
    }

    /// IE1's mods (`game = YEEF`) are IE1's only; IE2's (or none named) are IE2's only.
    #[test]
    fn mods_of_each_game() {
        assert!(fits_ie2("YEEF"));
        let (fire, ice, ie1) = (&crate::cartridge::versions()[0], crate::cartridge::version_of("BEBF").unwrap(), crate::cartridge::version_of("YEEF").unwrap());
        let g = |c: &[&str]| c.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(fits_game(&g(&[]), fire) && fits_game(&g(&[]), ice) && !fits_game(&g(&[]), ie1));
        assert!(fits_game(&g(&["YEEF"]), ie1) && !fits_game(&g(&["YEEF"]), fire));
        assert!(fits_game(&g(&["BEBF"]), fire) && !fits_game(&g(&["BEEF", "BEBF"]), ie1));
        assert!(!fits_game(&g(&["BOEJ"]), fire));
        let r = root("games-ie1");
        folder_mod(&r, "ie1-mod", "[mod]\nname = IE1\ngame = YEEF\n");
        folder_mod(&r, "ie2-mod", "[mod]\nname = IE2\n");
        let all = list_all(&r);
        std::fs::remove_dir_all(&r).unwrap();
        let ie1_list: Vec<_> = all.iter().filter(|m| fits_game(&m.games, ie1)).map(|m| m.id.as_str()).collect();
        let fire_list: Vec<_> = all.iter().filter(|m| fits_game(&m.games, fire)).map(|m| m.id.as_str()).collect();
        assert_eq!((ie1_list, fire_list), (vec!["ie1-mod"], vec!["ie2-mod"]));
    }

    #[test]
    fn install_replace_uninstall() {
        let r = root("install");
        let src = r.join("source");
        std::fs::create_dir_all(src.join("elite-pack").join("files")).unwrap();
        std::fs::write(src.join("elite-pack").join("mod.ini"), "[mod]\nname = Élite pack\nversion = 1.0\ngame = BEEF\n").unwrap();
        std::fs::write(src.join("elite-pack").join("files").join("a.bin"), b"x").unwrap();
        std::fs::create_dir_all(src.join("not-a-mod")).unwrap();
        std::fs::create_dir_all(src.join("ie3")).unwrap();
        std::fs::write(src.join("ie3").join("mod.ini"), "[mod]\nname = IE3\ngame = BOEJ\n").unwrap();
        let mut z = zip::ZipWriter::new(std::fs::File::create(src.join("mod-elite-pack-1.1.zip")).unwrap());
        z.start_file("mod.ini", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(b"[mod]\nname = \xc3\x89lite pack\nversion = 1.1\n").unwrap();
        z.finish().unwrap();

        let a = install(&r, &src.join("elite-pack")).unwrap();
        assert_eq!((a.id.as_str(), a.replaced), ("elite-pack", false));
        assert!(r.join("mods/elite-pack/files/a.bin").is_file());
        assert!(src.join("elite-pack/mod.ini").is_file()); // the original stays
        assert_eq!(code_of(&install(&r, &src.join("not-a-mod")).unwrap_err()).as_deref(), Some("mods.noModIni"));
        let params = |e: String| serde_json::from_str::<serde_json::Value>(&e).unwrap()["params"].clone();
        let other = install(&r, &src.join("ie3")).unwrap_err();
        assert_eq!(code_of(&other).as_deref(), Some("mods.otherGame"));
        let p = params(other);
        assert_eq!((p["name"].as_str(), p["game"].as_str(), p["fits"].as_str()), (Some("IE3"), Some("BOEJ"), Some("")));
        // Firestorm's mod while IE1 is open: it fits both halves of its region, and can be added to either.
        let ie1 = crate::cartridge::version_of("YEEF").unwrap();
        let p = params(install_for(&r, ie1, &src.join("elite-pack")).unwrap_err());
        assert_eq!((p["name"].as_str(), p["current"].as_str()), (Some("Élite pack"), Some("YEEF")));
        assert_eq!(p["fits"].as_str().unwrap().split(", ").collect::<std::collections::BTreeSet<_>>(), ["BEBF", "BEEF"].into());

        // Version 1.1 as a .zip takes the place of 1.0, enabled.
        set_enabled(&r, "elite-pack", true).unwrap();
        let b = install(&r, &src.join("mod-elite-pack-1.1.zip")).unwrap();
        assert_eq!((b.id.as_str(), b.replaced), ("mod-elite-pack-1.1.zip", true));
        assert_eq!(enabled_list(&r), ["mod-elite-pack-1.1.zip"]);
        assert_eq!(list(&r).len(), 1);

        uninstall(&r, "mod-elite-pack-1.1.zip").unwrap();
        assert!(list(&r).is_empty() && enabled_list(&r).is_empty());
        assert!(uninstall(&r, ".deleted").is_err());
        let kept = std::fs::read_dir(r.join("mods/.deleted")).unwrap().count();
        std::fs::remove_dir_all(&r).unwrap();
        assert_eq!(kept, 2);
    }

    #[test]
    fn install_rejects_bad_ids_and_caps_zip_ini() {
        let r = root("sec");
        let src = r.join("source");
        // Dot-prefixed and double-dot folder names are rejected even with a valid mod.ini.
        for bad_dir in [".hidden", ".deleted", "bad..mod"] {
            let d = src.join(bad_dir);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("mod.ini"), "[mod]\nname = Bad\n").unwrap();
            assert_eq!(code_of(&install(&r, &d).unwrap_err()).as_deref(), Some("mods.notAMod"), "{bad_dir}");
        }
        // Dot-prefixed, empty-stem, and double-dot zip names are rejected.
        for bad_zip in [".hidden.zip", "   .zip", "bad..mod.zip"] {
            let p = src.join(bad_zip);
            let mut z = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
            z.start_file("mod.ini", zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(b"[mod]\nname = Bad\n").unwrap();
            z.finish().unwrap();
            assert_eq!(code_of(&install(&r, &p).unwrap_err()).as_deref(), Some("mods.notAMod"), "{bad_zip}");
        }
        assert!(list(&r).is_empty());
        // Oversized mod.ini inside a zip is bounded to 64 KiB.
        let big = src.join("big-ini.zip");
        {
            let mut z = zip::ZipWriter::new(std::fs::File::create(&big).unwrap());
            z.start_file("mod.ini", zip::write::SimpleFileOptions::default()).unwrap();
            let mut payload = String::from("[mod]\nname = Big\n; ");
            payload.extend(std::iter::repeat_n('a', 128 * 1024));
            z.write_all(payload.as_bytes()).unwrap();
            z.finish().unwrap();
        }
        let ini = read_mod_ini(&big, true).unwrap();
        assert_eq!(ini.len(), MAX_MOD_INI_BYTES as usize);
        assert_eq!(game::ini_get(&ini, "mod", "name").as_deref(), Some("Big"));
        std::fs::remove_dir_all(&r).unwrap();
    }

    /// The .zip and folders players really have: put together on a Mac, downloaded from a code site,
    /// unpacked by Windows into a folder of the same name, a mod.ini saved by Notepad, a download cut
    /// short. What the game would not read as it is, is unpacked; the rest is said plainly.
    #[test]
    fn install_takes_mods_as_players_have_them() {
        let r = root("as-they-are");
        let src = r.join("source");
        std::fs::create_dir_all(&src).unwrap();
        let ini = b"[mod]\nname = Test\ngame = BEEF\n".as_slice();
        let zip_of = |name: &str, files: &[(&str, &[u8])]| {
            let p = src.join(name);
            let mut z = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
            for (n, bytes) in files {
                z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap();
                z.write_all(bytes).unwrap();
            }
            z.finish().unwrap();
            p
        };
        let one = |from: &Path| {
            let done = install(&r, from).unwrap_or_else(|e| panic!("{}: {e}", from.display()));
            let all = list(&r);
            assert_eq!(all.len(), 1, "{}", from.display());
            assert_eq!(all[0].id, done.id);
            assert!(!done.replaced);
            let seen = (done.id, all[0].name.clone(), all[0].games.clone());
            let mods = r.join("mods");
            let _ = std::fs::remove_dir_all(r.join("last"));
            std::fs::rename(&mods, r.join("last")).unwrap();
            seen
        };
        let ok = |id: &str, name: &str| (id.to_string(), name.to_string(), vec!["BEEF".to_string()]);
        let data = ("files/a.bin", b"x".as_slice());

        // As the game reads them: kept as they are.
        assert_eq!(one(&zip_of("top.zip", &[("mod.ini", ini), data])), ok("top.zip", "Test"));
        assert_eq!(one(&zip_of("in.zip", &[("Mod/mod.ini", ini), ("Mod/files/a.bin", b"x")])), ok("in.zip", "Test"));
        // Something beside the mod's folder, or deeper, or another case: unpacked.
        for (name, files) in [
            ("mac.zip", vec![("Mod/mod.ini", ini), ("Mod/files/a.bin", b"x".as_slice()), ("__MACOSX/Mod/._mod.ini", b"?".as_slice())]),
            ("deep.zip", vec![("Repo-main/Mod/mod.ini", ini), ("Repo-main/Mod/files/a.bin", b"x"), ("Repo-main/README.md", b"?")]),
            ("case.zip", vec![("Repo/a/Mod.ini", ini), ("Repo/a/files/a.bin", b"x")]),
        ] {
            let stem = name.trim_end_matches(".zip");
            assert_eq!(one(&zip_of(name, &files)), ok(stem, "Test"));
            assert!(r.join("last").join(stem).join("mod.ini").is_file() && r.join("last").join(stem).join("files/a.bin").is_file(), "{name}");
        }
        // Notepad: a mark before the first section, "Unicode", "ANSI".
        assert_eq!(one(&zip_of("mark.zip", &[("mod.ini", b"\xEF\xBB\xBF[Mod]\r\nName = \xC3\x89lite\r\nGame = BEEF\r\n")])), ok("mark.zip", "Élite"));
        assert_eq!(one(&zip_of("ansi.zip", &[("mod.ini", b"[mod]\r\nname = \xC9lite\r\ngame = BEEF\r\n")])), ok("ansi", "Élite"));
        let wide = src.join("wide");
        std::fs::create_dir_all(&wide).unwrap();
        let text: Vec<u8> = "\u{FEFF}[mod]\r\nname = Élite\r\ngame = BEEF\r\n".encode_utf16().flat_map(u16::to_le_bytes).collect();
        std::fs::write(wide.join("mod.ini"), text).unwrap();
        assert_eq!(one(&wide), ok("wide", "Élite"));
        assert!(std::fs::read_to_string(r.join("last/wide/mod.ini")).unwrap().starts_with("[mod]"));
        // "Extract all" of Windows: the mod's folder inside another.
        let outer = src.join("outer");
        std::fs::create_dir_all(outer.join("Inner/files")).unwrap();
        std::fs::write(outer.join("Inner/mod.ini"), "[mod]\nname = Élite\ngame = BEEF\n").unwrap();
        assert_eq!(one(&outer), ok("Inner", "Élite"));

        let why = |from: &Path| code_of(&install(&r, from).unwrap_err()).unwrap();
        assert_eq!(why(&zip_of("none.zip", &[data])), "mods.noModIni");
        assert_eq!(why(&zip_of("pack.zip", &[("A/mod.ini", ini), ("B/mod.ini", ini)])), "mods.several");
        std::fs::create_dir_all(outer.join("Other")).unwrap();
        std::fs::write(outer.join("Other/mod.ini"), ini).unwrap();
        assert_eq!(why(&outer), "mods.several");
        let whole = std::fs::read(zip_of("whole.zip", &[("mod.ini", ini), ("files/a.bin", &[7u8; 5000]), ("files/b.bin", b"some words, not packed smaller")])).unwrap();
        let bad = src.join("bad.zip");
        std::fs::write(&bad, &whole[..whole.len() / 2]).unwrap();
        assert_eq!(why(&bad), "mods.zipDamaged", "a download cut short");
        std::fs::write(&bad, b"Rar!\x1a\x07 not a zip").unwrap();
        assert_eq!(why(&bad), "mods.zipDamaged");
        let at = whole.windows(11).position(|w| w == b"files/b.bin").unwrap() + 15;
        let mut changed = whole.clone();
        changed[at] ^= 0xFF;
        std::fs::write(&bad, &changed).unwrap();
        assert_eq!(why(&bad), "mods.zipDamaged", "a byte changed inside");
        assert!(list(&r).is_empty() && !r.join("mods/.copy").exists());
        std::fs::remove_dir_all(&r).unwrap();
    }

    #[test]
    fn sync_builtin_skips_identical_files_and_updates_changed_ones() {
        let r = root("sync-idempotent");
        let sdk = r.join("sdk");
        let src_mod = sdk.join("mods/TexteHD");
        std::fs::create_dir_all(src_mod.join("sub")).unwrap();
        std::fs::write(src_mod.join("mod.ini"), "[mod]\nname = HD Text\ngame = BEEF, BEBF\n").unwrap();
        std::fs::write(src_mod.join("sub/data.bin"), b"abcdef").unwrap();

        let kits = kit_mod_dirs(&sdk);
        let fr = crate::cartridge::version_of("BEEF").unwrap();
        let mut seen = Vec::new();
        assert!(sync_builtin(&r, &kits, fr, &mut seen).unwrap());

        let dst_mod = r.join("mods/TexteHD");
        assert!(dirs_identical(&src_mod, &dst_mod));

        #[cfg(unix)]
        let inode_before = {
            use std::os::unix::fs::MetadataExt;
            std::fs::metadata(dst_mod.join("sub/data.bin")).unwrap().ino()
        };

        // Second sync with identical files must skip recopying completely.
        assert!(!sync_builtin(&r, &kits, fr, &mut seen).unwrap());
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            assert_eq!(std::fs::metadata(dst_mod.join("sub/data.bin")).unwrap().ino(), inode_before);
        }

        // Same size, different content -> detected and recopied.
        std::fs::write(src_mod.join("sub/data.bin"), b"abcxyz").unwrap();
        assert!(!dirs_identical(&src_mod, &dst_mod));
        assert!(!sync_builtin(&r, &kits, fr, &mut seen).unwrap());
        assert_eq!(std::fs::read(dst_mod.join("sub/data.bin")).unwrap(), b"abcxyz");

        // Extra stale file in target -> detected and cleaned up.
        std::fs::write(dst_mod.join("stale.tmp"), b"old").unwrap();
        assert!(!dirs_identical(&src_mod, &dst_mod));
        assert!(!sync_builtin(&r, &kits, fr, &mut seen).unwrap());
        assert!(!dst_mod.join("stale.tmp").exists());
        assert!(dirs_identical(&src_mod, &dst_mod));

        std::fs::remove_dir_all(&r).unwrap();
    }

    #[test]
    fn sync_builtin_serializes_concurrent_calls() {
        let r = root("sync-concurrent");
        let sdk = r.join("sdk");
        let src_mod = sdk.join("mods/TexteHD");
        std::fs::create_dir_all(&src_mod).unwrap();
        std::fs::write(src_mod.join("mod.ini"), "[mod]\nname = HD Text\ngame = BEEF, BEBF\n").unwrap();
        std::fs::write(src_mod.join("payload.bin"), vec![42u8; 8192]).unwrap();

        let kits = kit_mod_dirs(&sdk);
        let fr = crate::cartridge::version_of("BEEF").unwrap();
        let handles: Vec<_> = (0..6)
            .map(|_| {
                let r = r.clone();
                let kits = kits.clone();
                std::thread::spawn(move || {
                    let mut seen = Vec::new();
                    sync_builtin(&r, &kits, fr, &mut seen).unwrap();
                })
            })
            .collect();
        for h in handles {
            h.join().unwrap();
        }
        assert!(dirs_identical(&src_mod, &r.join("mods/TexteHD")));
        assert!(!r.join("mods/.copy-TexteHD").exists());
        assert!(!r.join("mods/.old-TexteHD").exists());
        std::fs::remove_dir_all(&r).unwrap();
    }

    #[test]
    fn ie3_3ds_folder_mods_cross_edition_conflicts_and_order() {
        let eu_codes = ["AXGP", "AXGZ", "AXBP", "AXBZ", "AXSP", "AXSZ"];
        for code in eu_codes {
            assert!(fits_ie2(code), "{code} must be recognized");
        }
        assert!(fits_ie2("AXGP, AXGZ, AXBP, AXBZ, AXSP, AXSZ"));

        let ogre = version("AXGP");
        let fire = version("BEEF");
        let ie1 = version("YEEF");
        let g = |c: &[&str]| c.iter().map(|s| s.to_string()).collect::<Vec<_>>();

        // Cross-edition compatibility across all 6 European 3DS editions (`ie3_eur`), isolated from DS.
        for code in eu_codes {
            let v = version(code);
            assert!(fits_game(&g(&["AXGP"]), v), "AXGP mod must fit {code}");
            assert!(fits_game(&g(&eu_codes), v), "all-EU mod must fit {code}");
            assert!(!fits_game(&g(&[]), v), "empty game= stays IE2-only, not {code}");
            assert!(!fits_game(&g(&["BEEF"]), v), "IE2 mod must not fit {code}");
            assert!(!fits_game(&g(&["YEEF"]), v), "IE1 mod must not fit {code}");
        }
        assert!(!fits_game(&g(&["AXGP"]), fire));
        assert!(!fits_game(&g(&["AXGP"]), ie1));

        let r = root("ie3-folder-e2e");
        let src = r.join("source");

        // Pack A uses hd/textures/ + romfs/ + include/ with single game code AXGP.
        let pack_a = src.join("ie3-hd-pack");
        std::fs::create_dir_all(pack_a.join("hd/textures")).unwrap();
        std::fs::create_dir_all(pack_a.join("romfs")).unwrap();
        std::fs::create_dir_all(pack_a.join("include/data")).unwrap();
        std::fs::write(pack_a.join("mod.ini"), "[mod]\nname = IE3 HD Pack\nversion = 1.0\nauthor = Community\ngame = AXGP\n").unwrap();
        std::fs::write(pack_a.join("hd/textures/0123456789ABCDEF.png"), b"png-a").unwrap();
        std::fs::write(pack_a.join("hd/textures/aaaaaaaaaaaaaaaa.png"), b"png-only-a").unwrap();
        std::fs::write(pack_a.join("romfs/ie3_a.fa"), b"arc-a").unwrap();
        std::fs::write(pack_a.join("include/data/shared.bin"), b"inc-a").unwrap();
        std::fs::write(pack_a.join("readme.txt"), b"ignored").unwrap();

        // Pack B uses native 3DS textures/ + romfs/ + include/ listing all 6 EU editions.
        let pack_b = src.join("ie3-textures-pack");
        std::fs::create_dir_all(pack_b.join("textures")).unwrap();
        std::fs::create_dir_all(pack_b.join("romfs")).unwrap();
        std::fs::create_dir_all(pack_b.join("include/data")).unwrap();
        std::fs::write(
            pack_b.join("mod.ini"),
            "[mod]\nname = IE3 Textures Pack\nversion = 2.0\ngame = AXGP, AXGZ, AXBP, AXBZ, AXSP, AXSZ\n",
        )
        .unwrap();
        std::fs::write(pack_b.join("textures/0123456789abcdef.png"), b"png-b").unwrap();
        std::fs::write(pack_b.join("textures/bbbbbbbbbbbbbbbb.png"), b"png-only-b").unwrap();
        std::fs::write(pack_b.join("romfs/ie3_a.fa"), b"arc-b").unwrap();
        std::fs::write(pack_b.join("include/data/shared.bin"), b"inc-b").unwrap();

        // A DS mod installed alongside must be rejected when targeting IE3 3DS.
        let ds_mod = src.join("ds-only");
        std::fs::create_dir_all(&ds_mod).unwrap();
        std::fs::write(ds_mod.join("mod.ini"), "[mod]\nname = DS Only\ngame = BEEF\n").unwrap();
        assert_eq!(code_of(&install_for(&r, ogre, &ds_mod).unwrap_err()).as_deref(), Some("mods.otherGame"));

        // Install both IE3 3DS folder mods; existing [video] settings in ie3ogre.ini must survive.
        std::fs::write(r.join("ie3ogre.ini"), "[video]\nresolution_3d = 2\n").unwrap();
        let inst_a = install_for(&r, ogre, &pack_a).unwrap();
        let inst_b = install_for(&r, ogre, &pack_b).unwrap();
        assert_eq!((inst_a.id.as_str(), inst_a.replaced), ("ie3-hd-pack", false));
        assert_eq!((inst_b.id.as_str(), inst_b.replaced), ("ie3-textures-pack", false));

        // replaced() covers hd/textures/, textures/ (normalized to hd/textures/), romfs/, and include/.
        assert_eq!(
            replaced(&r.join("mods/ie3-textures-pack"), false).into_iter().collect::<Vec<_>>(),
            ["hd/textures/0123456789abcdef.png", "hd/textures/bbbbbbbbbbbbbbbb.png", "include/data/shared.bin", "romfs/ie3_a.fa"]
        );

        // Enable both on AXGP: [mods] enabled is written to ie3ogre.ini in enable order.
        set_enabled_for(&r, ogre, "ie3-hd-pack", true).unwrap();
        set_enabled_for(&r, ogre, "ie3-textures-pack", true).unwrap();
        let ogre_ini = std::fs::read_to_string(r.join("ie3ogre.ini")).unwrap();
        assert_eq!(game::ini_get(&ogre_ini, "video", "resolution_3d").as_deref(), Some("2"));
        assert_eq!(game::ini_get(&ogre_ini, "mods", "enabled").as_deref(), Some("ie3-hd-pack,ie3-textures-pack"));

        // Cross-layout hd/textures/ vs textures/ conflict plus romfs/ and include/ conflicts detected.
        let list_ogre = list_for(&r, ogre);
        let a = list_ogre.iter().find(|m| m.id == "ie3-hd-pack").unwrap();
        let b = list_ogre.iter().find(|m| m.id == "ie3-textures-pack").unwrap();
        assert_eq!(
            a.conflicts,
            [Conflict {
                id: "ie3-textures-pack".into(),
                name: "IE3 Textures Pack".into(),
                files: vec!["hd/textures/0123456789abcdef.png".into(), "include/data/shared.bin".into(), "romfs/ie3_a.fa".into()],
                count: 3,
                wins: false,
            }]
        );
        assert!(b.conflicts[0].wins);

        // Reorder so ie3-hd-pack comes later and wins.
        move_enabled_for(&r, ogre, "ie3-textures-pack", -1).unwrap();
        assert_eq!(enabled_of(&r, "AXGP"), ["ie3-textures-pack", "ie3-hd-pack"]);
        let list_after = list_for(&r, ogre);
        assert!(list_after.iter().find(|m| m.id == "ie3-hd-pack").unwrap().conflicts[0].wins);
        assert!(!list_after.iter().find(|m| m.id == "ie3-textures-pack").unwrap().conflicts[0].wins);

        // Other EU 3DS editions see both installed mods while keeping independent INI enabled lists.
        for code in ["AXGZ", "AXBP", "AXBZ", "AXSP", "AXSZ"] {
            let other = version(code);
            let other_list = list_for(&r, other);
            assert_eq!(other_list.len(), 2, "{code} must list both EU 3DS mods");
            assert!(other_list.iter().all(|m| !m.enabled), "{code} starts with mods disabled");
        }
        set_enabled_for(&r, version("AXBZ"), "ie3-hd-pack", true).unwrap();
        assert_eq!(enabled_of(&r, "AXBZ"), ["ie3-hd-pack"]);
        assert_eq!(enabled_of(&r, "AXGP"), ["ie3-textures-pack", "ie3-hd-pack"]);

        // Disable, uninstall, list_deleted, and restore for AXGP.
        set_enabled_for(&r, ogre, "ie3-textures-pack", false).unwrap();
        assert_eq!(enabled_of(&r, "AXGP"), ["ie3-hd-pack"]);
        uninstall_for(&r, ogre, "ie3-hd-pack").unwrap();
        assert!(enabled_of(&r, "AXGP").is_empty());
        assert_eq!(list_deleted_for(&r, ogre).iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["ie3-hd-pack"]);
        assert!(list_deleted_for(&r, fire).is_empty(), "3DS deleted mod must not appear under IE2");
        assert_eq!(restore_for(&r, ogre, "ie3-hd-pack").unwrap(), "ie3-hd-pack");
        assert!(!list_for(&r, ogre).iter().find(|m| m.id == "ie3-hd-pack").unwrap().enabled);

        std::fs::remove_dir_all(&r).unwrap();
    }

    fn zip_of(path: &Path, files: &[(&str, &str)]) {
        let mut z = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        for (name, data) in files {
            z.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(data.as_bytes()).unwrap();
        }
        z.finish().unwrap();
    }

    #[test]
    fn a_harmful_ds_zip_is_not_installed() {
        let r = root("ds-zip-harmful");
        let src = r.join("source");
        std::fs::create_dir_all(&src).unwrap();
        let fire = version("BEEF");
        let ini = ("mod.ini", "[mod]\nname = Evil\nversion = 1.0\n");

        for (file, entry) in [("up.zip", "../escape.txt"), ("drive.zip", "C:/escape.txt"), ("root.zip", "/escape.txt")] {
            let zip = src.join(file);
            zip_of(&zip, &[ini, (entry, "bad")]);
            assert_eq!(code_of(&install_for(&r, fire, &zip).unwrap_err()).as_deref(), Some("mods.copyFailed"), "{entry}");
        }
        // A bomb: two entries that say they hold 1.5 GB each (the sizes of the zip's directory).
        let bomb = src.join("bomb.zip");
        zip_of(&bomb, &[ini, ("files/a.bin", "x"), ("files/b.bin", "x")]);
        let mut bytes = std::fs::read(&bomb).unwrap();
        let central: Vec<usize> = bytes.windows(4).enumerate().filter(|(_, w)| *w == b"PK\x01\x02").map(|(i, _)| i).collect();
        for at in &central[1..] {
            bytes[at + 24..at + 28].copy_from_slice(&1_500_000_000u32.to_le_bytes());
        }
        std::fs::write(&bomb, bytes).unwrap();
        let e = install_for(&r, fire, &bomb).unwrap_err();
        assert_eq!(code_of(&e).as_deref(), Some("mods.copyFailed"));
        assert!(e.contains("size limit"), "{e}");

        assert!(!r.join("mods/.copy").exists() && !r.join("escape.txt").exists());
        assert!(list_all_for(&r, fire).is_empty());
        std::fs::remove_dir_all(&r).unwrap();
    }

    #[test]
    fn the_mods_left_out_online_are_those_that_change_the_game() {
        let r = root("off-online");
        let mods = r.join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        let fire = version("BEEF");
        let ini = ("mod.ini", "[mod]\nname = x\n");
        // A music pack is allowed; one that hides a game file among its tracks is not.
        for (id, files) in [
            ("look.zip", vec![ini, ("hd/textures/tex_0.png", ""), ("hd/fonts.json", ""), ("music/a.wav", "")]),
            ("hidden.zip", vec![ini, ("music/a.wav", ""), ("Files/data_iz/logic/unitbase.dat", "")]),
            ("overlay.zip", vec![ini, ("overlays/ov012.bin.bps", "")]),
            ("program.zip", vec![("pack/mod.ini", ini.1), ("pack/arm9.bin.bps", "")]),
            ("unused.zip", vec![ini, ("files/a.bin", "")]),
        ] {
            zip_of(&mods.join(id), &files);
        }
        for id in ["look.zip", "hidden.zip", "overlay.zip", "program.zip"] {
            set_enabled_for(&r, fire, id, true).unwrap();
        }
        let off: Vec<String> = list_for(&r, fire).into_iter().filter(|m| m.off_online).map(|m| m.id).collect();
        assert_eq!(off, ["hidden.zip", "overlay.zip", "program.zip"]);
        std::fs::remove_dir_all(&r).unwrap();
    }

    #[test]
    fn ie3_3ds_zip_mod_unpacks_to_folder_and_blocks_traversal() {
        let r = root("ie3-zip-e2e");
        let src = r.join("source");
        std::fs::create_dir_all(&src).unwrap();
        let ogre = version("AXGP");

        // Build a .zip mod with a wrapper folder and __MACOSX junk.
        let zip_path = src.join("ie3-hd-zip.zip");
        {
            let mut z = zip::ZipWriter::new(std::fs::File::create(&zip_path).unwrap());
            for (name, data) in [
                ("pack/mod.ini", "[mod]\nname = IE3 Zip HD\nversion = 1.0\ngame = AXGP\n"),
                ("pack/hd/textures/0123456789abcdef.png", "png-v1"),
                ("__MACOSX/pack/._mod.ini", "junk"),
            ] {
                z.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
                z.write_all(data.as_bytes()).unwrap();
            }
            z.finish().unwrap();
        }

        // On 3DS, installing a .zip unpacks cleanly into a folder so ie-recomp-engine-3ds can load it.
        let installed = install_for(&r, ogre, &zip_path).unwrap();
        assert_eq!(installed.id, "ie3-hd-zip");
        assert!(!installed.replaced);
        assert!(r.join("mods/ie3-hd-zip").is_dir());
        assert!(r.join("mods/ie3-hd-zip/mod.ini").is_file());
        assert_eq!(std::fs::read(r.join("mods/ie3-hd-zip/hd/textures/0123456789abcdef.png")).unwrap(), b"png-v1");
        assert!(!r.join("mods/ie3-hd-zip/__MACOSX").exists());

        set_enabled_for(&r, ogre, "ie3-hd-zip", true).unwrap();
        assert_eq!(enabled_of(&r, "AXGP"), ["ie3-hd-zip"]);

        // Upgrading via a newer .zip replaces the folder and keeps it enabled in ie3ogre.ini.
        let zip_v2 = src.join("ie3-hd-zip-1.1.zip");
        {
            let mut z = zip::ZipWriter::new(std::fs::File::create(&zip_v2).unwrap());
            for (name, data) in [
                ("mod.ini", "[mod]\nname = IE3 Zip HD\nversion = 1.1\ngame = AXGP\n"),
                ("textures/0123456789abcdef.png", "png-v2"),
            ] {
                z.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
                z.write_all(data.as_bytes()).unwrap();
            }
            z.finish().unwrap();
        }
        let upgraded = install_for(&r, ogre, &zip_v2).unwrap();
        assert_eq!((upgraded.id.as_str(), upgraded.replaced), ("ie3-hd-zip-1.1", true));
        assert!(r.join("mods/ie3-hd-zip-1.1/textures/0123456789abcdef.png").is_file());
        assert_eq!(enabled_of(&r, "AXGP"), ["ie3-hd-zip-1.1"]);

        // Path traversal inside a 3DS .zip must be rejected cleanly with no leftover .copy dir.
        let evil = src.join("evil-pack.zip");
        {
            let mut z = zip::ZipWriter::new(std::fs::File::create(&evil).unwrap());
            for (name, data) in [
                ("mod.ini", "[mod]\nname = Evil\nversion = 1.0\ngame = AXGP\n"),
                ("../escape.png", "bad"),
            ] {
                z.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
                z.write_all(data.as_bytes()).unwrap();
            }
            z.finish().unwrap();
        }
        assert_eq!(code_of(&install_for(&r, ogre, &evil).unwrap_err()).as_deref(), Some("mods.copyFailed"));
        assert!(!r.join("mods/.copy").exists());
        assert!(!r.join("mods/evil-pack").exists());
        assert!(!r.join("mods/escape.png").exists());

        std::fs::remove_dir_all(&r).unwrap();
    }
}
