//! The games and their versions: the list, the one played, their pictures.

use super::*;

/// A version for the game menu.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct VersionInfo {
    pub(crate) code: &'static str,
    /// The interface's name: `games.<id>` (`fire`, `ice`, `ie1`, `ogre`, `bomb`, `spark`).
    pub(crate) id: &'static str,
    /// The game it is a version of (`ie2`, `ie1`, `ie3`).
    pub(crate) game: &'static str,
    /// Console platform (`nds` or `3ds`).
    pub(crate) platform: &'static str,
    /// Its region (FR, EU, IT, JP), its title in the cartridge's language, its files' stem.
    pub(crate) region: &'static str,
    pub(crate) title: &'static str,
    pub(crate) stem: &'static str,
    /// Its save and tables are known to the editors (otherwise they are read only).
    pub(crate) editor: bool,
    /// The kit plays it (otherwise its cartridge is kept and waits for a kit that does).
    pub(crate) playable: bool,
    /// Its game was made once (3DS): the next build is an update, not the first preparation.
    pub(crate) built: bool,
    /// Its cartridge was given: it can be played (after a preparation if needed).
    pub(crate) ready: bool,
    pub(crate) current: bool,
    /// Its cartridge's icon (DS 32 × 32 banner or 3DS 48 × 48 SMDH), once read from the cartridge (art.rs).
    pub(crate) icon: Option<String>,
    /// The languages of the cartridge's text (en, fr, it, ja, de).
    pub(crate) languages: &'static [&'static str],
    /// The launcher takes its cartridge (YEEJ is recognised only: the game menu shows it, greyed).
    pub(crate) supported: bool,
}

pub(crate) fn version_icon(d: &paths::Paths, v: &cartridge::Version) -> Option<String> {
    let art_dir = d.art_of(v);
    if v.is_3ds() && art::icon(&art_dir).is_none() {
        if let Some(dump) = cartridge_3ds::resolve_dump(d, v) {
            let _ = art::extract_icon_3ds(&dump, &art_dir);
        }
    }
    art::icon(&art_dir).map(|p| p.display().to_string())
}

#[tauri::command]
pub(crate) async fn versions() -> Vec<VersionInfo> {
    blocking_or_default(|| {
        let d = dirs();
        let sdk = prepare::Sdk::open(prepare::sdk_dir(&d));
        let sdk3 = prepare_3ds::Sdk3ds::open(prepare_3ds::sdk_dir(&d));
        let current = game::version().code;
        cartridge::versions()
            .iter()
            .map(|v| VersionInfo {
                code: v.code,
                id: v.id,
                game: v.game,
                platform: v.platform,
                region: v.region,
                title: v.title,
                stem: v.stem,
                editor: v.editor,
                playable: if v.is_3ds() { sdk3.as_ref().is_some_and(|s| s.supports(v)) } else { sdk.as_ref().is_some_and(|s| s.supports(v)) },
                built: !v.is_3ds() || prepare_3ds::module_path(&d, v).is_file(),
                ready: prepare::has_cartridge(&d, v),
                current: v.code == current,
                icon: version_icon(&d, v),
                languages: v.languages,
                supported: cartridge::supported(v),
            })
            .collect()
    })
    .await
}

/// What the home page shows of a game beside the one played: its pictures and its last save.
#[derive(serde::Serialize)]
pub(crate) struct GameCard {
    pub(crate) code: &'static str,
    /// The folder of the pictures read from its cartridge, once they are there.
    pub(crate) art: Option<String>,
    pub(crate) save: Option<saves::SaveFile>,
}

/// The save a version opens on, as the interface picks it (`firstSave` in useSaves.tsx): the one its game last used, else
/// its own cartridge's, else any it can play.
fn card_save(mut list: Vec<saves::SaveFile>, current: Option<String>, code: &str) -> Option<saves::SaveFile> {
    let at = list.iter().position(|s| Some(&s.id) == current.as_ref()).or_else(|| list.iter().position(|s| s.summary.code == code)).unwrap_or(0);
    (at < list.len()).then(|| list.swap_remove(at))
}

pub(crate) fn game_cards_in(d: &paths::Paths, root: &std::path::Path, saves_dir: &std::path::Path, codes: &[String]) -> Vec<GameCard> {
    codes
        .iter()
        .filter_map(|c| cartridge::version_of(c))
        .map(|v| GameCard {
            code: v.code,
            art: art::ready(&d.art_of(v)).map(|p| p.display().to_string()),
            save: card_save(saves::list_for(saves_dir, v.code), game::current_save_of(root, v), v.code),
        })
        .collect()
}

#[tauri::command]
pub(crate) async fn game_cards(codes: Vec<String>) -> Vec<GameCard> {
    blocking_or_default(move || game_cards_in(&dirs(), &root(), &root().join("saves"), &codes)).await
}

/// The game's lettering for the launcher's Arcade look, as a TrueType file: of the first European DS cartridge given.
/// Empty without one (the page keeps the launcher's fonts).
#[tauri::command]
pub(crate) async fn game_font(bold: bool) -> tauri::ipc::Response {
    let font = blocking_or_default(move || {
        let d = dirs();
        let mut given: Vec<_> = cartridge::versions().iter().filter(|v| !v.is_3ds() && v.region != "JP").collect();
        given.sort_by_key(|v| v.game); // IE1 first: its font is the one of the look
        given.iter().find_map(|v| game_font::from_cartridge(&mut nds::NdsFile::open(&prepare::cartridge_copy(&d, v)).ok()?, bold)).unwrap_or_default()
    });
    tauri::ipc::Response::new(font.await)
}

/// Best-effort backfill of the cartridge's icon (always) and ending stills (when `want_stills`
/// is true) into `<local>/art-<stem>/`. Returns whether any art files were written.
pub(crate) fn backfill_version_art(d: &paths::Paths, v: &cartridge::Version, want_stills: bool) -> bool {
    let art_dir = d.art_of(v);
    let need_stills = want_stills && art::ready(&art_dir).is_none();
    let need_icon = art::icon(&art_dir).is_none();
    if !(need_stills || need_icon) {
        return false;
    }
    if v.is_3ds() {
        let Some(dump) = cartridge_3ds::resolve_dump(d, v) else {
            return false;
        };
        return if need_stills {
            art::extract_3ds(&dump, &art_dir).map(|n| n > 0 || (need_icon && art::icon(&art_dir).is_some())).unwrap_or(false)
        } else {
            art::extract_icon_3ds(&dump, &art_dir).unwrap_or(false)
        };
    }
    let rom = prepare::cartridge_copy(d, v);
    if !rom.is_file() {
        return false;
    }
    if need_stills {
        art::extract_from_path(&rom, &art_dir).map(|n| n > 0 || (need_icon && art::icon(&art_dir).is_some())).unwrap_or(false)
    } else {
        art::extract_icon_from_path(&rom, &art_dir).unwrap_or(false)
    }
}

/// Plays another version (one whose cartridge was given): its saves, settings and mods list.
#[tauri::command]
pub(crate) fn set_version(app: tauri::AppHandle, code: String) -> Result<(), String> {
    OPS.check_idle("game.alreadyRunning", "prepare.wait").map_err(fail)?;
    let v = cartridge::version_of(&code).ok_or_else(|| fail("cartridge.wrongGame").with("name", "").with("code", &code))?;
    let d = dirs();
    prepare::choose_version(&d, v)?;
    if art::ready(&d.art_of(v)).is_none() {
        std::thread::spawn(move || {
            if backfill_version_art(&d, v, true) {
                use tauri::Emitter;
                let _ = app.emit("art-ready", ());
            }
        });
    }
    Ok(())
}

/// The copy of the version's cartridge (another version's of the same engine game for what they
/// share, such as the tables; never another game's or region's: IE1's tables are not IE2's, the
/// European text is not the French one).
pub(crate) fn cartridge_file(d: &paths::Paths) -> PathBuf {
    let own = prepare::cartridge_copy(d, game::version());
    if own.is_file() {
        return own;
    }
    cartridge::same_config(game::version()).map(|v| prepare::cartridge_copy(d, v)).find(|p| p.is_file()).unwrap_or(own)
}
