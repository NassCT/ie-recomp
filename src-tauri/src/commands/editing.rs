//! The editors of IE1, IE2 and IE3, and the wiki.

use super::*;

/// DS editor reads and writes only the checked table layouts; 3DS uses its separate guard.
fn editor_checked(v: &cartridge::Version) -> Result<(), String> {
    if !v.is_3ds() && v.supports_table_tools() {
        Ok(())
    } else {
        Err(fail("editor.regionNotChecked").with("version", v.id).with("region", v.region).into())
    }
}

/// The editor's players and special techniques (editor.rs): the game's, with the editor mod's changes.
#[tauri::command]
pub(crate) async fn editor_data(expected_code: Option<String>) -> Result<editor::Data, String> {
    blocking(move || {
        let (v, d) = edition_paths(expected_code.as_deref())?;
        editor_checked(v)?;
        editor::data(&table_cartridge_of(&d, v)?, &d.data)
    })
    .await
}

/// Capture the requested cartridge once, before the blocking job. A delayed request
/// must never read another version merely because the player switched the launcher.
struct WikiCartridge {
    version: &'static cartridge::Version,
    path: PathBuf,
}

impl WikiCartridge {
    fn resolve(code: Option<&str>) -> Result<Self, String> {
        Self::resolve_in(&dirs(), code)
    }

    fn resolve_in(dir: &paths::Paths, code: Option<&str>) -> Result<Self, String> {
        let version = match code {
            Some(code) => cartridge::version_of(code).ok_or_else(|| fail("world.unreadable"))?,
            None => game::version(), // for older callers without a version argument
        };
        let path = if version.is_3ds() {
            cartridge_3ds::resolve_dump(dir, version).ok_or_else(|| fail("world.noCartridge"))?
        } else {
            cartridge_file_of(dir, version)
        };
        Ok(Self { version, path })
    }

    fn dump(&self) -> Result<cartridge_3ds::RomFs3ds<std::fs::File>, String> {
        cartridge_3ds::RomFs3ds::open(&self.path).map_err(|e| fail("fs.readFailed").with("path", self.path.display()).detail(e).into())
    }
}

#[cfg(test)]
mod wiki_tests {
    use super::*;

    #[test]
    fn versioned_wiki_requests_keep_their_own_cartridge_paths() {
        let dir = paths::Paths::single(std::env::temp_dir().join(format!("ie-wiki-versions-{}", std::process::id())));
        let fire = WikiCartridge::resolve_in(&dir, Some("BEEF")).unwrap();
        let ice = WikiCartridge::resolve_in(&dir, Some("BEBF")).unwrap();
        let one = WikiCartridge::resolve_in(&dir, Some("YEEF")).unwrap();
        assert_eq!(fire.version.code, "BEEF");
        assert_eq!(ice.version.code, "BEBF");
        assert_eq!(one.version.code, "YEEF");
        assert_eq!(fire.path, prepare::cartridge_copy(&dir, fire.version));
        assert_eq!(ice.path, prepare::cartridge_copy(&dir, ice.version));
        assert_eq!(one.path, prepare::cartridge_copy(&dir, one.version));
        assert_ne!(fire.path, ice.path);
        assert!(WikiCartridge::resolve_in(&dir, Some("not a version")).is_err());
    }
}

/// The wiki's places, players, items and shops, from the requested cartridge (world.rs).
#[tauri::command]
pub(crate) async fn world_data(lang: Option<String>, version: Option<String>) -> Result<world::World, String> {
    let source = WikiCartridge::resolve(version.as_deref())?;
    blocking(move || if source.version.is_3ds() {
        world::ie3::read(&mut source.dump()?, lang.as_deref())
    } else {
        world::data(&source.path)
    })
    .await
}

/// The map of a place of the wiki, as a `data:` address.
#[tauri::command]
pub(crate) async fn world_map(id: String, version: Option<String>) -> Result<String, String> {
    let source = WikiCartridge::resolve(version.as_deref())?;
    blocking(move || {
        let picture = if source.version.is_3ds() {
            world::ie3::picture(&mut source.dump()?, &id).ok_or_else(|| fail("world.unreadable"))?
        } else {
            world::picture_of(&source.path, &id)?
        };
        Ok(avatar::data_url(picture))
    })
    .await
}

/// The portraits already read from a cartridge, and which one: the pages ask for them a screen at a time.
static FACES: std::sync::Mutex<Option<(std::path::PathBuf, std::sync::Arc<world::faces::Faces>)>> = std::sync::Mutex::new(None);

/// The portraits of that same cartridge; use the very same path for kits and scenes.
fn faces(source: &WikiCartridge) -> Result<std::sync::Arc<world::faces::Faces>, String> {
    let mut kept = FACES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, faces)) = kept.as_ref().filter(|(of, _)| *of == source.path) {
        return Ok(faces.clone());
    }
    let read = if source.version.is_3ds() {
        world::faces::Faces::ie3(&mut source.dump()?)
    } else {
        nds::NdsFile::open(&source.path).ok().and_then(|mut n| world::faces::Faces::ds(&mut n))
    };
    let faces = std::sync::Arc::new(read.ok_or_else(|| fail("world.unreadable"))?);
    *kept = Some((source.path.clone(), faces.clone()));
    Ok(faces)
}

/// The portraits of these players, as `data:` addresses; a player without one is left out.
#[tauri::command]
pub(crate) async fn world_faces(uids: Vec<u16>, version: Option<String>) -> Result<std::collections::HashMap<u16, String>, String> {
    let source = WikiCartridge::resolve(version.as_deref())?;
    blocking(move || {
        let faces = faces(&source)?;
        Ok(uids.into_iter().take(256).filter_map(|uid| Some((uid, avatar::data_url(faces.picture(uid)?)))).collect())
    })
    .await
}

/// The kits of a team in 3D (world/figure.rs), worn by a field player and a goalkeeper: for each one the
/// team has, which it is, the size of its figure and the figure, for the interface's `figure.ts`.
#[tauri::command]
pub(crate) async fn world_kits(team: u16, player: u16, keeper: u16, version: Option<String>) -> Result<tauri::ipc::Response, String> {
    let source = WikiCartridge::resolve(version.as_deref())?;
    blocking(move || {
        let faces = faces(&source)?;
        let worn = [(player, 0), (keeper, 1), (player, 2), (keeper, 3)];
        let figures = if source.version.is_3ds() {
            world::figure::ie3(&mut source.dump()?, &faces, team, &worn)
        } else {
            nds::NdsFile::open(&source.path).ok().and_then(|mut nds| world::figure::ds(&mut nds, &faces, team, &worn))
        };
        let mut out = vec![];
        for (kit, figure) in figures.ok_or_else(|| fail("world.unreadable"))? {
            let bytes = figure.bytes();
            out.extend((kit as u32).to_le_bytes().into_iter().chain((bytes.len() as u32).to_le_bytes()));
            out.extend(bytes);
        }
        Ok(tauri::ipc::Response::new(out))
    })
    .await
}

/// The scene of a special technique (world/scene.rs, for the interface's `scene.ts`), empty when it has none.
/// `ours`, `theirs`: who plays it, as [player, team, kit]; the first does the technique.
#[tauri::command]
pub(crate) async fn world_scene(technique: u16, ours: Vec<[u16; 3]>, theirs: Vec<[u16; 3]>, version: Option<String>) -> Result<tauri::ipc::Response, String> {
    let source = WikiCartridge::resolve(version.as_deref())?;
    blocking(move || {
        let faces = faces(&source)?;
        let roles = |all: Vec<[u16; 3]>| all.into_iter().map(|[uid, team, kit]| (uid, team, kit)).collect::<Vec<_>>();
        let (ours, theirs) = (roles(ours), roles(theirs));
        let scene = if source.version.is_3ds() {
            world::scene::ie3(&mut source.dump()?, &faces, technique, &ours, &theirs)
        } else {
            let mut nds = nds::NdsFile::open(&source.path).map_err(|_| fail("world.unreadable"))?;
            world::scene::ds(&mut nds, &faces, technique, &ours, &theirs)
        };
        Ok(tauri::ipc::Response::new(scene.map_or(vec![], |s| s.bytes())))
    })
    .await
}

/// What the scene of a technique sounds like (world/scene.rs, for the interface's `sceneSound.ts`), empty when it is silent.
#[tauri::command]
pub(crate) async fn world_scene_sound(technique: u16, version: Option<String>) -> Result<tauri::ipc::Response, String> {
    let source = WikiCartridge::resolve(version.as_deref())?;
    blocking(move || {
        let sound = if source.version.is_3ds() {
            world::scene::ie3_heard(&mut source.dump()?, technique)
        } else {
            let mut nds = nds::NdsFile::open(&source.path).map_err(|_| fail("world.unreadable"))?;
            world::scene::ds_heard(&mut nds, technique)
        };
        Ok(tauri::ipc::Response::new(sound.unwrap_or_default()))
    })
    .await
}

/// The editor's Inazuma Eleven 3 page (editor_3ds.rs): the 3DS cartridge's players (with the editor
/// mod's changes), techniques, items and experience curves. `lang`: the language the players'
/// names are shown in (the interface's at first), when the cartridge has it.
#[tauri::command]
pub(crate) async fn editor_3ds_data(lang: Option<String>, expected_code: Option<String>) -> Result<editor_3ds::Data, String> {
    blocking(move || {
        let (v, d) = edition_paths(expected_code.as_deref())?;
        let mut romfs = open_3ds_dump_in(&d, v)?;
        let edits = editor_3ds::read_edits(&d.data.join("mods").join(editor_3ds::mod_id(v)));
        editor_3ds::read(&mut romfs, lang.as_deref(), &edits)?.ok_or_else(|| fail("editor.ie3Tables").into())
    })
    .await
}

fn open_3ds_dump_in(d: &paths::Paths, v: &cartridge::Version) -> Result<cartridge_3ds::RomFs3ds<std::fs::File>, String> {
    if !v.is_3ds() || !v.supports_table_tools() {
        return Err(fail("editor.regionNotChecked").with("version", v.id).with("region", v.region).into());
    }
    let dump = table_cartridge_of(d, v)?;
    cartridge_3ds::RomFs3ds::open(&dump).map_err(|e| fail("fs.readFailed").with("path", dump.display()).detail(e).into())
}

/// Makes the tables of an IE3 editor mod received from someone else, from this player's cartridge and the
/// changes of its `editor.json`. It keeps the name it came with.
pub(crate) fn remake_3ds_mod(d: &paths::Paths, v: &cartridge::Version, dir: &std::path::Path, name: &str) -> Result<(), String> {
    let mut romfs = open_3ds_dump_in(d, v)?;
    let b123 = cartridge_3ds::B123Index::open(&mut romfs).ok().flatten().ok_or_else(|| fail("editor.ie3Tables"))?;
    let units = editor_3ds::Units::read(&b123, &mut romfs).ok_or_else(|| fail("editor.ie3Tables"))?;
    editor_3ds::write_mod(&units, v.code, dir, &editor_3ds::received_edits(dir)?)?;
    editor_3ds::write_name_pictures(&units, &b123, &mut romfs, dir, &editor_3ds::read_edits(dir))?;
    let ini = dir.join("mod.ini");
    let text = std::fs::read_to_string(&ini).unwrap_or_default();
    editor_3ds::write_file(&ini, game::ini_set(&text, "mod", "name", name).as_bytes())
}

/// Saves the IE3 editor's changes in its mod (`mods/editor-<stem>/`) and enables it, or turns it
/// off when nothing is changed any more; returns how many records it changes. `lang`: the
/// language of the players' names sent, `text_lang` that of the techniques' and teams' names (the
/// other languages' names are kept); `players`, `techniques`, `teams` and the lists after: every record of its kind
/// the mod changes or that was changed (a list not sent keeps the mod's changes of its kind).
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(crate) async fn editor_3ds_save(lang: String, players: Vec<editor_3ds::Player>, techniques: Option<Vec<editor_3ds::Technique>>, teams: Option<Vec<editor_3ds::Team>>, text_lang: Option<String>, items: Option<Vec<editor::Item>>, shops: Option<Vec<editor::Shop>>, formations: Option<Vec<editor::Formation>>, matches: Option<Vec<editor::Match>>, rules: Option<Vec<editor::Rule>>, expected_code: Option<String>) -> Result<usize, String> {
    blocking(move || {
        let (_guard, v, d) = reserve_edition_paths(expected_code.as_deref())?;
        let mut romfs = open_3ds_dump_in(&d, v)?;
        let b123 = cartridge_3ds::B123Index::open(&mut romfs).ok().flatten().ok_or_else(|| fail("editor.ie3Tables"))?;
        let units = editor_3ds::Units::read(&b123, &mut romfs).ok_or_else(|| fail("editor.ie3Tables"))?;
        let id = editor_3ds::mod_id(v);
        let r = d.data;
        let dir = r.join("mods").join(&id);
        let text_lang = text_lang.unwrap_or_else(|| lang.clone());
        let mut edits = units.edits_from_all(&editor_3ds::read_edits(&dir), &lang, &text_lang, &players, techniques.as_deref(), teams.as_deref())?;
        edits.play.take(editor_3ds_tables::Sent { items, shops, formations, matches, rules });
        let count = editor_3ds::write_mod(&units, v.code, &dir, &edits)?;
        // the names some screens show as pictures are drawn into them too (name_pictures.rs)
        editor_3ds::write_name_pictures(&units, &b123, &mut romfs, &dir, &editor_3ds::read_edits(&dir))?;
        mods::editor_saved(&r, v, &id, count)?;
        Ok(count)
    })
    .await
}

/// Saves the edited players and techniques in the editor mod; returns how many it changes.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(crate) async fn editor_save(players: Vec<editor::Player>, techniques: Vec<editor::Technique>, teams: Vec<editor::Team>, matches: Option<Vec<editor::Match>>, items: Option<Vec<editor::Item>>, shops: Option<Vec<editor::Shop>>, rules: Option<Vec<editor::Rule>>, formations: Option<Vec<editor::Formation>>, expected_code: Option<String>) -> Result<usize, String> {
    blocking(move || {
        let (_guard, v, d) = reserve_edition_paths(expected_code.as_deref())?;
        editor_checked(v)?;
        let (matches, items, shops) = (matches.unwrap_or_default(), items.unwrap_or_default(), shops.unwrap_or_default());
        let (rules, formations) = (rules.unwrap_or_default(), formations.unwrap_or_default());
        editor::save_for(&table_cartridge_of(&d, v)?, &d.data, v, editor::Edits { version: 0, players, techniques, teams, matches, items, shops, rules, formations }, table_rows::read_by_kit(&prepare::sdk_dir(&d)))
    })
    .await
}
