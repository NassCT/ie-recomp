//! The environment of the programs the launcher starts (the game, the compiler, the file
//! explorer). Run as an AppImage, the launcher gets variables meant for itself alone: the AppImage
//! runtime's (`APPDIR`, `APPIMAGE`, `ARGV0`, `OWD`) and those of linuxdeploy's AppRun hooks (GTK,
//! GIO and GStreamer folders inside the AppImage, `XDG_DATA_DIRS` with the AppImage's
//! `usr/share` first). A program started with them loads the AppImage's own modules, built on
//! Ubuntu 22.04, and through them its older libraries: the game's log filled with
//! `xkbcommon: ERROR: …/Compose: unrecognized keysym "dead_hamza"` on Fedora 45, as its
//! libxkbcommon 1.4 did not know the system's newer Compose file. Those programs get the
//! player's own environment back: every entry inside the AppImage is taken out of the path
//! lists, and the variables only the AppImage sets are removed.

use std::ffi::OsString;
use std::process::Command;

/// Set by the AppImage runtime or the AppRun hooks, never meant for another program.
const APPIMAGE_ONLY: &[&str] = &["APPDIR", "APPIMAGE", "ARGV0", "OWD", "APPIMAGE_GTK_THEME", "GST_REGISTRY_REUSE_PLUGIN_SCANNER"];

/// What to change in `vars` (the launcher's environment) for a program it starts: a variable to
/// set again (`Some`) or to remove (`None`). Nothing when the launcher (`exe`) is not inside
/// `APPDIR`: run any other way, its environment is the player's.
pub fn changes(vars: &[(String, String)], exe: &str) -> Vec<(String, Option<String>)> {
    let Some(appdir) = vars.iter().find(|(k, _)| k == "APPDIR").map(|(_, v)| v.trim_end_matches('/')) else {
        return Vec::new();
    };
    if !appdir.starts_with('/') || appdir.len() < 2 || !inside(exe, appdir) {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (k, v) in vars {
        if APPIMAGE_ONLY.contains(&k.as_str()) {
            out.push((k.clone(), None));
            continue;
        }
        // linuxdeploy-plugin-gtk sets the theme (Adwaita, light or dark) whatever the player had.
        if k == "GTK_THEME" && v.starts_with("Adwaita:") {
            out.push((k.clone(), None));
            continue;
        }
        let mut value = v.as_str();
        // The GTK hook puts "<APPDIR>/usr/share:/usr/share:" before the player's list.
        let hook = format!("{appdir}/usr/share:/usr/share:");
        if k == "XDG_DATA_DIRS" {
            value = value.strip_prefix(hook.as_str()).unwrap_or(value);
        }
        if value == v.as_str() && !v.contains(appdir) {
            continue;
        }
        let kept: Vec<&str> = value.split(':').filter(|e| !e.is_empty() && !inside(e, appdir)).collect();
        let new = (!kept.is_empty()).then(|| kept.join(":"));
        if new.as_deref() != Some(v.as_str()) {
            out.push((k.clone(), new));
        }
    }
    out
}

/// `path` is `dir` or inside it (the hooks write `<APPDIR>//usr/lib/...`).
fn inside(path: &str, dir: &str) -> bool {
    path.strip_prefix(dir).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// Gives `cmd` the player's environment (see the module): nothing changes outside an AppImage.
pub fn apply(cmd: &mut Command) -> &mut Command {
    if cfg!(target_os = "linux") {
        let vars: Vec<(String, String)> = std::env::vars_os().filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?))).collect();
        let exe = std::env::current_exe().ok().and_then(|p| p.to_str().map(str::to_string)).unwrap_or_default();
        for (k, v) in changes(&vars, &exe) {
            match v {
                Some(v) => cmd.env(k, OsString::from(v)),
                None => cmd.env_remove(k),
            };
        }
    }
    cmd
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    /// The variables of the AppImage built by Tauri (runtime, GTK and GStreamer hooks).
    #[test]
    fn appimage_variables_are_taken_back() {
        let a = "/tmp/.mount_IE-RecaKfoBA";
        let vars = env(&[
            ("APPDIR", a),
            ("APPIMAGE", "/home/p/Applications/IE-Recomp.AppImage"),
            ("ARGV0", "./IE-Recomp.AppImage"),
            ("OWD", "/home/p"),
            ("GTK_THEME", "Adwaita:dark"),
            ("GTK_DATA_PREFIX", a),
            ("GTK_PATH", "/tmp/.mount_IE-RecaKfoBA//usr/lib/gtk-3.0"),
            ("GIO_MODULE_DIR", "/tmp/.mount_IE-RecaKfoBA//usr/lib/gio/modules"),
            ("GTK_IM_MODULE_FILE", "/tmp/.mount_IE-RecaKfoBA//usr/lib/gtk-3.0/3.0.0/immodules.cache"),
            ("GST_PLUGIN_SYSTEM_PATH_1_0", "/tmp/.mount_IE-RecaKfoBA/usr/lib/gstreamer-1.0"),
            ("GST_REGISTRY_REUSE_PLUGIN_SCANNER", "no"),
            ("XDG_DATA_DIRS", "/tmp/.mount_IE-RecaKfoBA/usr/share:/usr/share:/home/p/.local/share/flatpak/exports/share:/usr/local/share:/usr/share"),
            ("LD_LIBRARY_PATH", "/tmp/.mount_IE-RecaKfoBA/usr/lib:/opt/cuda/lib64"),
            ("HOME", "/home/p"),
            ("WAYLAND_DISPLAY", "wayland-0"),
            ("PATH", "/usr/local/bin:/usr/bin"),
        ]);
        let c = changes(&vars, "/tmp/.mount_IE-RecaKfoBA/usr/bin/ie2-launcher");
        let get = |k: &str| c.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
        for gone in ["APPDIR", "APPIMAGE", "ARGV0", "OWD", "GTK_THEME", "GTK_DATA_PREFIX", "GTK_PATH", "GIO_MODULE_DIR", "GTK_IM_MODULE_FILE", "GST_PLUGIN_SYSTEM_PATH_1_0", "GST_REGISTRY_REUSE_PLUGIN_SCANNER"] {
            assert_eq!(get(gone), Some(None), "{gone}");
        }
        // The player's own lists come back, without the AppImage's entries.
        assert_eq!(get("XDG_DATA_DIRS"), Some(Some("/home/p/.local/share/flatpak/exports/share:/usr/local/share:/usr/share".into())));
        assert_eq!(get("LD_LIBRARY_PATH"), Some(Some("/opt/cuda/lib64".into())));
        // The rest is left alone.
        for kept in ["HOME", "WAYLAND_DISPLAY", "PATH"] {
            assert_eq!(get(kept), None, "{kept}");
        }
    }

    /// No list of the player's: the GTK hook's XDG_DATA_DIRS ends with ":", which goes away.
    #[test]
    fn empty_lists_are_removed() {
        let vars = env(&[("APPDIR", "/opt/ie/"), ("XDG_DATA_DIRS", "/opt/ie/usr/share:/usr/share:"), ("LD_LIBRARY_PATH", "/opt/ie/usr/lib")]);
        let c = changes(&vars, "/opt/ie/usr/bin/ie2-launcher");
        assert!(c.contains(&("XDG_DATA_DIRS".into(), None)));
        assert!(c.contains(&("LD_LIBRARY_PATH".into(), None)));
        // A folder whose name only begins like APPDIR is not inside it.
        let vars = env(&[("APPDIR", "/opt/ie"), ("GTK_PATH", "/opt/ie2/lib")]);
        assert_eq!(changes(&vars, "/opt/ie/usr/bin/ie2-launcher"), vec![("APPDIR".to_string(), None)]);
    }

    /// Not run from the AppImage (the installed or built launcher): nothing changes.
    #[test]
    fn outside_an_appimage_nothing_changes() {
        assert!(changes(&env(&[("HOME", "/home/p"), ("GTK_THEME", "Adwaita:dark")]), "/usr/bin/ie2-launcher").is_empty());
        assert!(changes(&env(&[("APPDIR", "/opt/other"), ("GTK_PATH", "/opt/other/lib")]), "/usr/bin/ie2-launcher").is_empty());
    }

    /// The game started through `apply` does not see the AppImage's variables.
    #[cfg(target_os = "linux")]
    #[test]
    fn apply_leaves_a_plain_environment_alone() {
        let mut cmd = Command::new("true");
        apply(&mut cmd);
        if std::env::var_os("APPDIR").is_none() {
            assert_eq!(cmd.get_envs().count(), 0);
        }
    }
}
