//! Errors shown to the player: a stable code and its parameters, translated by the interface
//! (`errors.<code>` in `src/i18n/locales/*.json`). The commands keep `Result<T, String>`: the
//! string is the JSON `{"code": "...", "params": {...}, "message": "<English text>"}`, where the
//! English message is only a fallback. Low-level details (OS or library errors) go in the
//! `detail` parameter, untranslated.
//!
//! ```ignore
//! return Err(fail("mods.otherGame").with("game", game).into());
//! std::fs::copy(a, b).map_err(|e| fail("mods.copyFailed").detail(e))?;
//! ```

use std::collections::BTreeMap;
use std::fmt;

/// Every code and its English text (`{name}`: a parameter). Kept in step with the `errors`
/// section of `en.json` by the `matches_en_json` test.
pub const MESSAGES: &[(&str, &str)] = &[
    // Files
    ("fs.createFailed", "Could not create {path}: {detail}"),
    ("fs.readFailed", "Could not read {path}: {detail}"),
    ("fs.writeFailed", "Could not write {path}: {detail}"),
    ("fs.writeDiskFull", "Could not write {path} (is the disk full?): {detail}"),
    ("fs.notAllowed", "IE Recomp is not allowed to write in {path}. Check that this folder is not read-only and that your antivirus does not protect it, then try again."),
    ("folders.unknown", "Unknown folder: {name}"),
    ("folders.openFailed", "Could not open {path}: {detail}"),
    ("settings.damaged", "The launcher’s settings were damaged: what could not be read is back to its default. Your saves are not touched."),
    ("settings.writeFailed", "Could not save the settings: {detail}"),
    ("settings.unknown", "Unknown setting: {id}"),
    ("settings.editionChanged", "The edition changed before settings were saved. Try again."),
    ("settings.preparationNoticesFailed", "Could not verify or read these notices."),
    ("settings.badValue", "The setting {id} does not accept \"{value}\""),
    // Playing
    ("game.inventoryUnavailable", "Could not verify the installed games. Check again before playing or choosing a cartridge."),
    ("game.notFound", "The game cannot be found: {path}"),
    ("game.editionChanged", "The selected edition changed before this action. Try again."),
    ("game.alreadyRunning", "The game is already running"),
    ("game.launchFailed", "Could not start {path}: {detail}"),
    // Saves
    ("saves.notASave", "“{id}” is not a save from the saves/ folder"),
    ("saves.notIe2", "This file is not a recognised Inazuma Eleven save"),
    ("saves.empty", "This save file is empty (no game saved yet)"),
    ("saves.corrupt", "This save file is damaged (invalid checksum)"),
    ("saves.otherGame", "This save is for {game} — {region} ({code}): switch to that version before importing it"),
    ("saves.otherVersion", "This save was made with {game} — {region} ({code}), not with the version played ({current})"),
    ("saves.copyFailed", "Could not copy the save: {detail}"),
    ("saves.exportFailed", "Could not copy to {path}: {detail}"),
    ("saves.deleteFailed", "Could not delete {id}: {detail}"),
    ("saves.labelFailed", "Could not save the name: {detail}"),
    ("saves.marksFailed", "Could not save the save marks: {detail}"),
    ("saves.closeGameToDelete", "Close the game before deleting a save"),
    ("saves.notDeleted", "“{id}” is not a save from the saves/deleted folder"),
    ("saves.restoreFailed", "Could not put {id} back: {detail}"),
    ("saves.noGoodCopy", "No good copy of {id} was found"),
    ("saves.repairOldGame", "The repair needs the latest version of the game: update the game, then try again"),
    ("saves.repairFailed", "The game could not put {id} back. Nothing was changed: close the game, then try again"),
    // Quick saves
    ("states.notAState", "“{id}” is not a quick save of this version"),
    ("states.deleteFailed", "Could not delete {id}: {detail}"),
    ("states.closeGame", "Close the game before deleting a quick save"),
    // Safety copies
    ("backups.sizeRange", "Safety copies can use from 50 MB to 1 GB, or be unlimited"),
    ("backups.copyFailed", "Could not make the safety copy: {detail}"),
    ("backups.notACopy", "“{id}” is not a safety copy"),
    ("backups.restoreFailed", "Could not restore the copy: {detail}"),
    ("backups.integrityFailed", "This safety copy is incomplete or damaged. No active save was changed: {detail}"),
    ("backups.recoveryPending", "An interrupted save update needs recovery. Original files are retained. Try again before playing: {detail}"),
    ("backups.closeGameToRestore", "Close the game before restoring a copy"),
    // Mods
    ("mods.notInFolder", "“{id}” is not a mod from the mods/ folder"),
    ("mods.builtin", "“{id}” comes with the game: it can be turned off, not uninstalled"),
    ("mods.nativeChanged", "The native mod changed. Refresh the list and review it again."),
    ("mods.nativeBlocked", "“{id}” is a code mod that cannot run here: {problem}"),
    ("mods.notAMod", "A mod is a folder or a .zip"),
    ("mods.noModIni", "{file} is not a mod: it has no mod.ini"),
    ("mods.zipDamaged", "{file} is damaged or is not a real .zip: download it again"),
    ("mods.zipPassword", "{file} has a password: unpack it, then add the folder"),
    ("mods.several", "{file} holds several mods: unpack it, then add them one by one"),
    ("mods.otherGame", "“{name}” is made for {game}, not for the game open"),
    ("mods.alreadyThere", "{id} is already in the mods folder"),
    ("mods.exportWhole", "{file} is a whole file of the game: a mod to share holds only changes (.bps, data.json)"),
    ("mods.copyFailed", "Could not copy the mod: {detail}"),
    ("mods.unreadable", "The copied mod cannot be read"),
    ("mods.removeFailed", "Could not remove {id}: {detail}"),
    ("mods.notEnabled", "“{id}” is not turned on: only mods in use have a place in the order"),
    ("mods.notDeleted", "“{id}” is not an uninstalled mod"),
    ("mods.restoreFailed", "Could not put {id} back: {detail}"),
    // Screenshots
    ("shots.atomicUnavailable", "This device cannot move screenshots safely without overwriting. The original was kept."),
    ("shots.changed", "The screenshot or gallery changed. Refresh the gallery and try again."),
    ("shots.notAShot", "“{id}” is not a screenshot from the screenshots folder"),
    ("shots.deleteFailed", "Could not delete {id}: {detail}"),
    ("shots.notDeleted", "“{id}” is not a deleted screenshot"),
    ("shots.restoreFailed", "Could not put {id} back: {detail}"),
    ("shots.copyFailed", "Could not copy the picture: {detail}"),
    // Old installation
    ("migrate.notAnInstall", "This folder is not a game installation: it has neither a saves folder nor an edition settings file"),
    ("migrate.sameFolder", "Select a separate installation folder, not a linked or overlapping data folder"),
    ("migrate.changed", "The content changed since the preview. Review the inventory again."),
    ("migrate.settingsFailed", "Could not copy the settings: {detail}"),
    // Android game modules (android.rs, decision 0010)
    ("android.noAddon", "The Android part of game version {version} is not published: update the game, then try again"),
    ("android.addonUnreadable", "The Android part of the game is damaged ({detail}): try again"),
    ("android.licenceNotAccepted", "Read and accept the Android NDK licence first"),
    ("android.ndkDownloadFailed", "Downloading Android's NDK failed ({detail}). Check the connection, then try again."),
    ("android.ndkDamaged", "The downloaded NDK is damaged (different SHA-1): try again"),
    ("android.ndkExtractFailed", "Could not unpack Android's NDK: {detail}"),
    ("android.badKey", "The Android signing key cannot be read: {detail}"),
    ("android.noNetwork", "No local network found: connect this PC to the same Wi-Fi as your phone"),
    ("android.documentRequired", "Choose the file in the Android system picker to grant access."),
    ("android.noModule", "No Android module to send: make your game’s module first"),
    ("android.noPort", "Cannot open the connection for the phone: {detail}"),
    ("android.gameNotReady", "Prepare the game on this PC first: the Android module is built from it"),
    ("android.packageFailed", "Could not write the Android module: {detail}"),
    ("android.alreadyRunning", "The Android module is already being built"),
    ("android.wait", "The Android module is being built: wait for the end, or cancel it"),
    // Cartridge
    ("cartridge.notNds", "This file is not a DS cartridge (.nds)"),
    ("cartridge.wrongGame", "This is neither Inazuma Eleven 2 (Firestorm, Blizzard) nor Inazuma Eleven (cartridge “{name}”, code {code})"),
    ("cartridge.otherVersion", "This cartridge is {given}, not {wanted}. Give your {wanted} cartridge, or choose {given} in the game menu at the top."),
    ("cartridge.notSupported", "This is {title} ({region}, {language}, {code}): the launcher recognises it, but this cartridge is not supported yet"),
    ("cartridge.modified", "This cartridge is a modified version ({variant}) that is not supported yet"),
    ("cartridge.unknown", "This copy is not the one expected. The launcher needs an unchanged copy: a translated or modified one does not work. If you made it from your own cartridge, something probably went wrong: copy it again. SHA-1: {sha1}, expected: {expected}"),
    ("cartridge.badSha1", "Invalid SHA-1"),
    ("cartridge.copyDiskFull", "Could not copy the cartridge (is the disk full?): {detail}"),
    ("cartridge.copyFailed", "Could not copy the cartridge: {detail}"),
    ("cartridge.not3ds", "This file is not a 3DS cartridge dump."),
    ("cartridge.encrypted3ds", "This dump is encrypted. Decrypt it with GodMode9 (Decrypt file)."),
    ("cartridge.ie3NotSupported", "This version of Inazuma Eleven 3 is not supported yet."),
    ("cartridge.truncated3ds", "The dump is cut short. Dump the cartridge again."),
    // Editor
    ("editor.cartridgeNotLinked", "Associate the original cartridge of this edition before using the editor or randomizer on Android."),
    ("editor.noCartridge", "Prepare the game first: the editor reads the copied cartridge"),
    ("editor.notIe2", "The copied cartridge has no tables of Inazuma Eleven 2"),
    // The wiki (world.rs)
    ("world.noCartridge", "Prepare the game first: the wiki reads the copied cartridge"),
    ("world.unreadable", "The places of this cartridge could not be read"),
    // The randomizer (randomizer.rs)
    ("randomizer.badSeed", "A seed is 1 to {max} characters, on one line"),
    ("randomizer.noSpoiler", "This randomizer has no spoiler on this PC (it was made elsewhere): make it again here to see it"),
    ("randomizer.badOptions", "The randomizer's options could not be read"),
    ("editor.badName", "“{name}” does not fit: at most 31 letters of the game's font"),
    ("editor.badNameMax", "“{name}” does not fit: at most {max} letters of the game's font"),
    ("editor.badValue", "Invalid {what}: {value}"),
    ("editor.regionNotChecked", "The editor does not know the tables of this cartridge ({region}) yet"),
    ("editor.ie3Tables", "The tables of Inazuma Eleven 3 could not be read from the cartridge"),
    // Save editor
    ("saveEdit.badChecksum", "This save's checksums are wrong: it is not edited"),
    ("saveEdit.badValue", "Invalid {what}: {value}"),
    ("saveEdit.ie1", "This field is not verified for Inazuma Eleven 1 saves"),
    ("saveEdit.closeGame", "Close the game before editing a save"),
    ("saveEdit.regionNotChecked", "Saves of this cartridge cannot be edited yet: their layout has not been checked for this region"),
    // Teams shared between saves
    ("sharedTeam.notATeam", "This file is not a team shared from a save"),
    ("sharedTeam.badFile", "This team file is damaged"),
    ("sharedTeam.otherGame", "This team comes from another game: both saves must be of the same Inazuma Eleven"),
    ("sharedTeam.fewPlayers", "Starters in this team: {count}. A match needs {min}"),
    ("sharedTeam.full", "This save already holds {max} teams: remove one first"),
    ("sharedTeam.noTeam", "There is no team in this place"),
    // Preparing the game
    ("prepare.closeGame", "The game is still running: close it before preparing"),
    ("prepare.wait", "A cartridge is being prepared: wait for the end, or cancel it on the home page"),
    ("prepare.otherLauncher", "Another IE Recomp is preparing or updating a game on this computer: wait for it to finish, then try again"),
    ("prepare.previousKitBack", "The new version of the game could not be built on this computer: the previous one is back. If a game still needs to be set up, start it again. The log says why."),
    ("prepare.diskFull", "The disk is full ({path}). Free some space (about 2 GB per game), then try again."),
    ("prepare.crashed", "The preparation stopped unexpectedly: the log says why"),
    ("prepare.statusUnavailable", "The preparation status could not be verified. Check it again before starting another job."),
    ("prepare.mobileInterrupted", "The phone preparation stopped without a confirmed result. Select the same cartridge to reuse any work that was kept."),
    ("prepare.mobileCartridgeUnknown", "This cartridge was not recognised by the installed phone kit. Choose a supported original cartridge or update the kit."),
    ("prepare.mobileDiskFull", "There is not enough free internal storage to prepare this game. Free some space, then select the same cartridge again."),
    ("prepare.mobileLocalFileRequired", "A locally readable cartridge file is needed. Copy your cartridge to local storage, then select it again."),
    ("prepare.reprepareRequired", "This edition is already installed. Use “Prepare again” to confirm its replacement."),
    ("prepare.reprepareConfirmAgain", "Replacement confirmation is no longer valid. Your existing module is kept. Confirm again and choose the same cartridge."),
    ("prepare.wrongReprepareEdition", "This cartridge is not the edition you confirmed."),
    ("prepare.mobileInstallFailed", "The new module could not be installed. Check storage and close the game, then try again."),
    ("prepare.mobileReadFailed", "The selected cartridge could not be read on this phone. Select the original local file again."),
    ("prepare.mobileCompileFailed", "The phone preparation did not finish. Check available storage and try the same cartridge again."),
    ("prepare.noKit", "The game is not downloaded yet"),
    ("prepare.alreadyRunning", "The preparation is already running"),
    ("prepare.cancelled", "Preparation cancelled"),
    ("prepare.cartridgeMissing", "The cartridge cannot be found: drop it again"),
    ("prepare.cartridgeReadFailed", "Could not read the cartridge: {detail}"),
    ("prepare.extractFailed", "Reading the cartridge failed: the log says why"),
    ("prepare.kitIncomplete", "The kit is incomplete (manifest.tsv): {detail}"),
    ("prepare.kitTooOld", "This version of the game needs an update: update the game, then try again"),
    ("prepare.noGameKit", "This game needs its own kit, which is not available yet"),
    ("prepare.recompileFailed", "Translating the code failed: the log says why"),
    ("prepare.compileFailed", "Building the game failed: the log says why"),
    (
        "prepare.compilerMissing",
        "No C++ compiler on this computer. On macOS, install Apple’s Command Line Tools (the window that just opened, or “xcode-select --install” in Terminal); on Linux, the g++ package. Then try again.",
    ),
    ("prepare.linkFailed", "Putting the game together failed: the log says why"),
    ("prepare.replaceFailed", "Could not replace the game (is it open?): {detail}"),
    ("prepare.compilerDownloadFailed", "Downloading the compiler failed ({detail}). Check the connection, then try again."),
    ("prepare.compilerDamaged", "The downloaded compiler is damaged (different SHA-256): try again"),
    ("prepare.compilerExtractFailed", "Could not extract the compiler: {detail}"),
    ("prepare.compilerIncomplete", "The extracted compiler is incomplete"),
    ("prepare.compilerBlocked", "Windows does not let the compiler start: an antivirus is probably blocking it. Allow the folder {path} in it, then try again."),
    // Updates
    ("updates.unknownTarget", "Unknown update: {target}"),
    ("updates.closeGame", "Close the game before updating"),
    ("updates.preparing", "Wait for the preparation to finish before updating"),
    ("updates.alreadyRunning", "An update is already running"),
    ("updates.rateLimited", "GitHub is refusing for now (too many requests): try again in a moment"),
    ("updates.repoNotFound", "The releases repository ({repo}) cannot be found"),
    ("updates.httpStatus", "GitHub answers {status}"),
    ("updates.offline", "No connection to GitHub: check the Internet connection"),
    ("updates.network", "Could not talk to GitHub: {detail}"),
    ("updates.badResponse", "Unreadable answer from GitHub: {detail}"),
    ("updates.interrupted", "Download interrupted: {detail}"),
    ("updates.incomplete", "Incomplete download ({got} bytes out of {size})"),
    ("updates.noChecksums", "The release has no sha256sums.txt: it is incomplete"),
    ("updates.notInChecksums", "{file} is not in sha256sums.txt"),
    ("updates.damaged", "{file} is damaged (different checksum): try again"),
    ("updates.kitUnreadable", "Unreadable kit: {detail}"),
    ("updates.kitIncomplete", "This kit has no version.txt: it is incomplete"),
    ("updates.oldKitInUse", "The old kit is in use: {detail}"),
    ("updates.noGameRelease", "No version of the game is published yet"),
    ("updates.noKitForSystem", "Version {version} has no kit for this system"),
    ("updates.noLauncherRelease", "No version of the launcher is published yet"),
    ("updates.noLauncherForSystem", "Version {version} has no launcher for this system"),
    ("updates.installerFailed", "The installer does not start: {detail}"),
    ("updates.openImageFailed", "The new version’s disk image does not open: {detail}"),
    ("updates.replaceFailed", "The launcher cannot be replaced: {detail}"),
    ("updates.placeFailed", "The new launcher could not be put in place: {detail}"),
    ("updates.managed", "This copy is kept up to date by the game launcher that installed it"),
    ("updates.cannotRun", "Version {version} does not run on this computer: nothing was changed"),
    ("updates.portable", "This portable copy does not update itself: download the new version from the releases page"),
    ("updates.noPrevious", "There is no previous version to go back to"),
    ("updates.devKit", "A development kit is in use (IE_RECOMP_DEV_KIT): kit updates are off"),
    ("updates.devKitMissing", "The development kit cannot be found: {path}"),
    ("updates.devKitFailed", "The development kit could not be installed: {detail}"),
    // Logs and bug reports (report.rs)
    ("logs.notALog", "“{name}” is not a game log"),
    ("logs.exportFailed", "Could not copy to {path}: {detail}"),
    ("logs.copyFailed", "Could not copy the log: {detail}"),
    ("report.noTitle", "The report needs a title"),
    ("report.tooManyShots", "{max} screenshots at most"),
    ("report.badShot", "{name} is not a PNG, JPEG or WebP picture"),
    ("report.pathNotAllowed", "This file is outside the allowed folders: {path}"),
    ("report.shotTooBig", "{name} is over {max} MB"),
    ("report.notConfigured", "This version cannot send reports: save it and post it on Discord"),
    ("report.network", "Could not send the report: {detail}"),
    ("report.tooMany", "Too many reports from this computer: try again in a few minutes"),
    ("report.tooManyToday", "Too many reports from this computer today: try again tomorrow, or post on Discord"),
    ("report.refused", "The report was refused (error {status})"),
    ("report.zipFailed", "Could not write {path}: {detail}"),
    // Links
    ("links.unknown", "Unknown link: {name}"),
    ("links.openFailed", "Could not open the link: {detail}"),
    // Launcher music player (player.rs)
    ("player.audioTimeout", "The audio output did not answer"),
    ("player.audioOpenFailed", "Could not open the audio output: {detail}"),
    ("player.decodeFailed", "Could not read the music track: {detail}"),
    // Android APK archive and signing (apk.rs)
    ("apk.invalidArchive", "Invalid APK/ZIP archive"),
    ("apk.tooLarge", "The APK exceeds the 4 GiB limit"),
    // Account legal consents, DSA appeals, and player reports (account.rs, decision 0014)
    ("account.badDocKind", "Unknown legal document type"),
    ("account.badDocVersion", "Invalid legal document version"),
    ("account.badAppealText", "Write an explanation of 1 to 2,000 characters to submit an appeal"),
    ("account.appealAlreadySubmitted", "An appeal has already been submitted for this sanction"),
    ("account.sanctionRevoked", "This sanction has already been lifted"),
    ("account.badReportCategory", "Unknown report category"),
    ("account.badReportReason", "Write a valid report reason (1 to 500 characters)"),
    ("account.badReportContext", "Invalid report context"),
    ("account.cannotReportSelf", "You cannot report your own account"),
];

/// An error for the player: a code from [`MESSAGES`] and its parameters.
#[derive(Debug, Clone, PartialEq)]
pub struct Fail {
    pub code: &'static str,
    pub params: BTreeMap<String, String>,
}

pub fn fail(code: &'static str) -> Fail {
    debug_assert!(MESSAGES.iter().any(|(c, _)| *c == code), "unknown error code {code}");
    Fail { code, params: BTreeMap::new() }
}

impl Fail {
    pub fn with(mut self, key: &str, value: impl fmt::Display) -> Fail {
        self.params.insert(key.to_string(), value.to_string());
        self
    }

    /// The low-level cause (an OS or library error), shown as is. If `e` is already a JSON-encoded
    /// `Fail`, extracts its plain message so nested errors never leak raw JSON into the UI.
    pub fn detail(self, e: impl fmt::Display) -> Fail {
        let raw = e.to_string();
        let plain = message_of(&raw).unwrap_or(raw);
        self.with("detail", plain)
    }

    /// The English text, with its parameters.
    pub fn message(&self) -> String {
        let template = MESSAGES.iter().find(|(c, _)| *c == self.code).map_or(self.code, |(_, m)| m);
        self.params.iter().fold(template.to_string(), |text, (k, v)| text.replace(&format!("{{{k}}}"), v))
    }
}

impl fmt::Display for Fail {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.message())
    }
}

impl From<Fail> for String {
    fn from(f: Fail) -> String {
        serde_json::json!({ "code": f.code, "params": f.params, "message": f.message() }).to_string()
    }
}

/// The code of an error string made by [`Fail`] (`None` for any other string).
pub fn code_of(error: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(error).ok()?;
    v.get("code")?.as_str().map(String::from)
}

/// A file of ours that could not be written: a full disk or a folder closed to us is said in the player's language.
pub fn write_failed(path: &std::path::Path, e: std::io::Error) -> String {
    refused("fs.writeFailed", path, e)
}

/// The same for a folder of ours that could not be made.
pub fn create_failed(path: &std::path::Path, e: std::io::Error) -> String {
    refused("fs.createFailed", path, e)
}

fn refused(code: &'static str, path: &std::path::Path, e: std::io::Error) -> String {
    disk_full_or(path, e, |e| match e.kind() {
        std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::ReadOnlyFilesystem => fail("fs.notAllowed").with("path", path.display()).into(),
        _ => fail(code).with("path", path.display()).detail(e).into(),
    })
}

/// The same, with its own words when it is not the disk.
pub fn disk_full_or(path: &std::path::Path, e: std::io::Error, other: impl FnOnce(std::io::Error) -> String) -> String {
    match e.kind() {
        std::io::ErrorKind::StorageFull | std::io::ErrorKind::QuotaExceeded => fail("prepare.diskFull").with("path", path.display()).into(),
        _ => other(e),
    }
}

/// The plain message of an error string made by [`Fail`] (`None` for any other string).
pub fn message_of(error: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(error).ok()?;
    let _ = v.get("code")?.as_str()?;
    v.get("message")?.as_str().map(String::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_string() {
        let s: String = fail("mods.otherGame").with("name", "Mod").with("game", "BOEJ").into();
        let v: serde_json::Value = serde_json::from_str(&s).unwrap();
        assert_eq!(v["code"], "mods.otherGame");
        assert_eq!(v["params"]["game"], "BOEJ");
        assert_eq!(v["message"], "“Mod” is made for BOEJ, not for the game open");
        assert_eq!(code_of(&s).as_deref(), Some("mods.otherGame"));
        assert_eq!(code_of("plain text"), None);
    }

    #[test]
    fn detail_unwraps_nested_fail_json() {
        let inner: String = fail("updates.incomplete").with("got", 10).with("size", 20).into();
        let outer: String = fail("android.ndkDownloadFailed").detail(&inner).into();
        let v: serde_json::Value = serde_json::from_str(&outer).unwrap();
        assert_eq!(v["code"], "android.ndkDownloadFailed");
        let detail = v["params"]["detail"].as_str().unwrap();
        assert!(!detail.contains("\"code\""), "nested detail must not contain raw JSON: {detail}");
        assert!(detail.contains("10") && detail.contains("20"));
    }

    /// Every code in MESSAGES matches en.json, and every errors.* key in en.json is in MESSAGES.
    #[test]
    fn what_stops_a_write_is_said() {
        use std::io::{Error, ErrorKind};
        let code = |made: fn(&std::path::Path, Error) -> String, kind: ErrorKind| code_of(&made(std::path::Path::new("x"), Error::from(kind))).unwrap();
        for made in [write_failed as fn(&std::path::Path, Error) -> String, create_failed] {
            assert_eq!(code(made, ErrorKind::StorageFull), "prepare.diskFull");
            assert_eq!(code(made, ErrorKind::PermissionDenied), "fs.notAllowed");
            assert_eq!(code(made, ErrorKind::ReadOnlyFilesystem), "fs.notAllowed");
        }
        assert_eq!(code(write_failed, ErrorKind::NotFound), "fs.writeFailed");
        assert_eq!(code(create_failed, ErrorKind::NotFound), "fs.createFailed");
    }

    #[test]
    fn matches_en_json() {
        let en: serde_json::Value = serde_json::from_str(include_str!("../../src/i18n/locales/en.json")).unwrap();
        let mut seen = std::collections::BTreeSet::new();
        for (code, text) in MESSAGES {
            assert!(seen.insert(*code), "duplicate error code {code} in MESSAGES");
            let (group, key) = code.split_once('.').unwrap();
            let want = text.replace('{', "{{").replace('}', "}}");
            assert_eq!(en["errors"][group][key].as_str(), Some(want.as_str()), "errors.{code} in en.json");
        }
        for (group, entries) in en["errors"].as_object().unwrap() {
            for (key, _) in entries.as_object().unwrap() {
                let code = format!("{group}.{key}");
                assert!(seen.contains(code.as_str()), "errors.{code} in en.json missing from MESSAGES");
            }
        }
    }
}
