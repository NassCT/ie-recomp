//! Mises à jour (feuille de route 2.3.c, fiche de décision 0006) : le kit du jeu et le launcher
//! viennent des versions (« Releases ») du dépôt **public** `NassCT/ie-recomp-launcher`, sans
//! compte ni jeton : le joueur télécharge le launcher, le lance, et reçoit ses mises à jour. Le
//! moteur reste privé : son kit est publié ici (ni jeu, ni données).
//!
//! Deux suites de versions dans le même dépôt, reconnues à leur étiquette :
//!
//! - Le **kit** (étiquette `jeu-vX.Y.Z`, `ie-recomp-kit-<version>-<système>.zip`) : `dsd`, `ntr-recomp`, le
//!   runtime en C++, SDL3, les succès. Il est rangé dans `kit/` du dossier local ; changer de kit
//!   fait refaire le jeu (prepare.rs), la cartouche et le compilateur restent.
//! - Le **launcher** (étiquette `launcher-vX.Y.Z`, `ie-recomp-<système>.exe`) : un seul fichier,
//!   remplacé pendant qu'il tourne (l'ancien est renommé, puis effacé au lancement suivant).
//!
//! Chaque version publie aussi `sha256sums.txt` : tout fichier téléchargé est vérifié avant usage.

use crate::paths::Paths;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// Le dépôt public des versions.
pub const RELEASES: &str = "NassCT/ie-recomp-launcher";
const API: &str = "https://api.github.com";
const SUMS: &str = "sha256sums.txt";

/// Le nom de l'installateur Windows dans les versions du launcher.
pub const SETUP: &str = "ie-recomp-setup.exe";
pub const OS: &str = if cfg!(windows) { "windows" } else if cfg!(target_os = "macos") { "macos" } else { "linux" };

// ---------- les versions ----------

#[derive(Debug, Deserialize, Clone)]
pub struct Asset {
    pub name: String,
    pub size: u64,
    #[serde(default)]
    pub browser_download_url: String,
}

/// Quelle suite de versions : le kit du jeu ou le launcher.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Kit,
    Launcher,
}

impl Kind {
    pub fn prefix(self) -> &'static str {
        match self {
            Kind::Kit => "jeu-v",
            Kind::Launcher => "launcher-v",
        }
    }
}

#[derive(Debug, Deserialize, Clone)]
pub struct Release {
    pub tag_name: String,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub published_at: Option<String>,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub prerelease: bool,
    pub assets: Vec<Asset>,
}

impl Release {
    /// « jeu-v0.1.42 » → 0.1.42 (et à quelle suite elle appartient).
    pub fn version(&self) -> Option<semver::Version> {
        let tag = self.tag_name.trim();
        let rest = [Kind::Kit, Kind::Launcher].iter().find_map(|k| tag.strip_prefix(k.prefix())).unwrap_or(tag);
        parse_version(rest)
    }

    pub fn kind(&self) -> Option<Kind> {
        [Kind::Kit, Kind::Launcher].into_iter().find(|k| self.tag_name.starts_with(k.prefix()))
    }

    fn asset(&self, pred: impl Fn(&str) -> bool) -> Option<&Asset> {
        self.assets.iter().find(|a| pred(&a.name))
    }

    pub fn kit_asset(&self) -> Option<&Asset> {
        self.asset(|n| n.starts_with("ie-recomp-kit-") && n.ends_with(&format!("-{OS}.zip")))
    }

    pub fn launcher_asset(&self) -> Option<&Asset> {
        let ext = if cfg!(windows) { ".exe" } else { "" };
        self.asset(|n| n == format!("ie-recomp-{OS}{ext}"))
    }

    /// L'installateur Windows (NSIS), publié à côté du fichier seul depuis la 0.1.1.
    pub fn setup_asset(&self) -> Option<&Asset> {
        if cfg!(windows) { self.asset(|n| n == SETUP) } else { None }
    }
}

pub fn parse_version(s: &str) -> Option<semver::Version> {
    semver::Version::parse(s.trim().trim_start_matches('v')).ok()
}

fn client() -> Result<reqwest::blocking::Client, String> {
    reqwest::blocking::Client::builder()
        .user_agent(concat!("IE-Recomp-launcher/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| e.to_string())
}

/// Le message à montrer pour une réponse de GitHub qui n'est pas un succès.
fn http_error(status: reqwest::StatusCode) -> String {
    match status.as_u16() {
        403 | 429 => "GitHub refuse pour l'instant (trop de demandes) : réessaie dans un moment".into(),
        404 => format!("le dépôt des versions ({RELEASES}) est introuvable"),
        s => format!("GitHub répond {s}"),
    }
}

fn net_error(e: reqwest::Error) -> String {
    if e.is_timeout() || e.is_connect() {
        "pas de connexion à GitHub : vérifie Internet".into()
    } else {
        format!("échange avec GitHub impossible : {e}")
    }
}

/// Les versions publiées (sans brouillons ni préversions), la plus récente d'abord.
pub fn releases() -> Result<Vec<Release>, String> {
    let r = client()?
        .get(format!("{API}/repos/{RELEASES}/releases?per_page=50"))
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .send()
        .map_err(net_error)?;
    if !r.status().is_success() {
        return Err(http_error(r.status()));
    }
    let list: Vec<Release> = r.json().map_err(|e| format!("réponse de GitHub illisible : {e}"))?;
    Ok(list.into_iter().filter(|r| !r.draft && !r.prerelease).collect())
}

/// La plus récente d'une suite (`None` : aucune encore), parmi `list`.
pub fn latest_of(list: &[Release], kind: Kind) -> Option<Release> {
    list.iter().filter(|r| !r.draft && !r.prerelease && r.kind() == Some(kind) && r.version().is_some()).max_by_key(|r| r.version()).cloned()
}

pub fn latest(kind: Kind) -> Result<Option<Release>, String> {
    Ok(latest_of(&releases()?, kind))
}

/// Télécharge un fichier d'une version dans `dest` (écrit à côté puis renommé).
pub fn download(asset: &Asset, dest: &Path, progress: &mut dyn FnMut(f64)) -> Result<(), String> {
    let mut r = client()?
        .get(&asset.browser_download_url)
        .timeout(std::time::Duration::from_secs(600))
        .send()
        .map_err(net_error)?;
    if !r.status().is_success() {
        return Err(http_error(r.status()));
    }
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let part = dest.with_extension("part");
    let mut out = std::fs::File::create(&part).map_err(|e| format!("écriture de {} impossible : {e}", part.display()))?;
    let total = asset.size.max(1) as f64;
    let mut got = 0u64;
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = r.read(&mut buf).map_err(|e| format!("téléchargement interrompu : {e}"))?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        got += n as u64;
        progress((got as f64 / total).min(1.0));
    }
    drop(out);
    if got != asset.size {
        let _ = std::fs::remove_file(&part);
        return Err(format!("téléchargement incomplet ({got} octets sur {})", asset.size));
    }
    std::fs::rename(&part, dest).map_err(|e| e.to_string())
}

/// L'empreinte attendue de `name` dans un `sha256sums.txt` (« <hex>  <nom> »).
pub fn expected_sum(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|l| {
        let (hash, file) = l.trim().split_once(char::is_whitespace)?;
        (file.trim().trim_start_matches('*') == name).then(|| hash.to_ascii_lowercase())
    })
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    let mut f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Télécharge un fichier d'une version et le vérifie avec le `sha256sums.txt` de la même version.
fn fetch_checked(rel: &Release, asset: &Asset, dest: &Path, progress: &mut dyn FnMut(f64)) -> Result<(), String> {
    let sums_asset = rel.asset(|n| n == SUMS).ok_or("la version n'a pas de sha256sums.txt : elle est incomplète")?;
    let sums_path = dest.with_file_name(SUMS);
    download(sums_asset, &sums_path, &mut |_| {})?;
    let sums = std::fs::read_to_string(&sums_path).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&sums_path);
    let want = expected_sum(&sums, &asset.name).ok_or_else(|| format!("{} n'est pas dans sha256sums.txt", asset.name))?;
    download(asset, dest, progress)?;
    let got = sha256_file(dest)?;
    if got != want {
        let _ = std::fs::remove_file(dest);
        return Err(format!("{} est abîmé (empreinte différente) : réessaie", asset.name));
    }
    Ok(())
}

// ---------- le kit ----------

/// Le dossier du kit téléchargé.
pub fn kit_dir(paths: &Paths) -> PathBuf {
    paths.local.join("kit")
}

/// Range le kit d'un .zip dans `kit/` : extrait à côté, puis échangé d'un coup (un kit à moitié
/// écrit n'est jamais utilisé). Le dossier commun du .zip (`ie-recomp-kit/`) est retiré.
pub fn install_kit(paths: &Paths, zip_path: &Path) -> Result<(), String> {
    let kit = kit_dir(paths);
    let fresh = paths.local.join("kit.new");
    let old = paths.local.join("kit.old");
    let _ = std::fs::remove_dir_all(&fresh);
    let mut archive = zip::ZipArchive::new(std::fs::File::open(zip_path).map_err(|e| e.to_string())?).map_err(|e| format!("kit illisible : {e}"))?;
    let names: Vec<PathBuf> = (0..archive.len()).filter_map(|i| archive.by_index(i).ok()?.enclosed_name()).collect();
    let prefix = names.first().and_then(|p| p.components().next()).map(|c| PathBuf::from(c.as_os_str()));
    let common = prefix.filter(|p| names.iter().all(|n| n.starts_with(p)) && names.iter().any(|n| n != p));
    for i in 0..archive.len() {
        let mut f = archive.by_index(i).map_err(|e| e.to_string())?;
        let Some(name) = f.enclosed_name() else { continue };
        let rel = match &common {
            Some(c) => name.strip_prefix(c).map(Path::to_path_buf).unwrap_or(name),
            None => name,
        };
        if rel.as_os_str().is_empty() {
            continue;
        }
        let out = fresh.join(&rel);
        if f.is_dir() {
            std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            continue;
        }
        if let Some(d) = out.parent() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        let mut w = std::fs::File::create(&out).map_err(|e| e.to_string())?;
        std::io::copy(&mut f, &mut w).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        if let Some(mode) = f.unix_mode() {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&out, std::fs::Permissions::from_mode(mode));
        }
    }
    if !fresh.join("version.txt").is_file() {
        let _ = std::fs::remove_dir_all(&fresh);
        return Err("ce kit n'a pas de version.txt : il est incomplet".into());
    }
    let _ = std::fs::remove_dir_all(&old);
    if kit.exists() {
        std::fs::rename(&kit, &old).map_err(|e| format!("l'ancien kit est utilisé : {e}"))?;
    }
    std::fs::rename(&fresh, &kit).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&old);
    Ok(())
}

/// Où en est une mise à jour, pour l'écran.
#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub step: &'static str,
    pub progress: f64,
}

/// Télécharge et range la dernière version du kit ; renvoie sa version.
pub fn update_kit(paths: &Paths, report: &dyn Fn(Step)) -> Result<String, String> {
    report(Step { step: "check", progress: -1.0 });
    let rel = latest(Kind::Kit)?.ok_or("aucune version du jeu n'est encore publiée")?;
    let asset = rel.kit_asset().ok_or_else(|| format!("la version {} n'a pas de kit pour ce système", rel.tag_name))?.clone();
    let zip = paths.downloads().join(&asset.name);
    fetch_checked(&rel, &asset, &zip, &mut |p| report(Step { step: "download", progress: p }))?;
    report(Step { step: "install", progress: -1.0 });
    install_kit(paths, &zip)?;
    let _ = std::fs::remove_file(&zip);
    Ok(rel.version().map(|v| v.to_string()).unwrap_or(rel.tag_name))
}

// ---------- le launcher ----------

/// Comment le nouveau launcher a été posé.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placed {
    /// Le fichier a pris la place de l'ancien : il faut relancer le launcher.
    Swapped,
    /// L'installateur tourne (barre de progression, sans questions) : le launcher doit se fermer,
    /// l'installateur le relance à la fin.
    Installer,
}

/// Met le launcher à la dernière version ; renvoie sa version et comment il a été posé. Sous
/// Windows, l'installateur s'en charge (menu Démarrer, « Ajouter ou supprimer des programmes » à
/// jour) ; sinon le fichier remplace l'ancien : on ne peut pas écrire sur un .exe ouvert, mais on
/// peut le renommer.
pub fn update_launcher(paths: &Paths, report: &dyn Fn(Step)) -> Result<(String, Placed), String> {
    report(Step { step: "check", progress: -1.0 });
    let rel = latest(Kind::Launcher)?.ok_or("aucune version du launcher n'est encore publiée")?;
    let version = rel.version().map(|v| v.to_string()).unwrap_or(rel.tag_name.clone());
    let downloads = paths.downloads();
    if let Some(setup) = rel.setup_asset().cloned() {
        let file = downloads.join(&setup.name);
        fetch_checked(&rel, &setup, &file, &mut |p| report(Step { step: "download", progress: p }))?;
        report(Step { step: "install", progress: -1.0 });
        // /P : sans questions, avec sa barre ; /UPDATE : garde les raccourcis ; /R : relance le launcher.
        std::process::Command::new(&file)
            .args(["/P", "/UPDATE", "/R"])
            .spawn()
            .map_err(|e| format!("l'installateur ne démarre pas : {e}"))?;
        return Ok((version, Placed::Installer));
    }
    let asset = rel.launcher_asset().ok_or_else(|| format!("la version {} n'a pas de launcher pour ce système", rel.tag_name))?.clone();
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let new = downloads.join(&asset.name);
    fetch_checked(&rel, &asset, &new, &mut |p| report(Step { step: "download", progress: p }))?;
    report(Step { step: "install", progress: -1.0 });
    swap_exe(&exe, &new)?;
    Ok((version, Placed::Swapped))
}

fn old_exe(exe: &Path) -> PathBuf {
    with_suffix(exe, ".old")
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(suffix);
    PathBuf::from(s)
}

/// Le nouveau launcher prend la place de l'ancien, qui est gardé à côté jusqu'au prochain lancement.
pub fn swap_exe(exe: &Path, new: &Path) -> Result<(), String> {
    let old = old_exe(exe);
    let _ = std::fs::remove_file(&old);
    std::fs::rename(exe, &old).map_err(|e| format!("le launcher ne peut pas être remplacé : {e}"))?;
    let placed = std::fs::rename(new, exe).or_else(|_| std::fs::copy(new, exe).map(|_| ()));
    if let Err(e) = placed {
        let _ = std::fs::rename(&old, exe); // on remet l'ancien
        return Err(format!("le nouveau launcher n'a pas pu être posé : {e}"));
    }
    let _ = std::fs::remove_file(new);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(exe, std::fs::Permissions::from_mode(0o755));
    }
    Ok(())
}

/// Au lancement : l'ancien launcher et l'installateur laissés par une mise à jour sont effacés
/// (l'ancien launcher s'appelait `<exe>.ancien` avant `<exe>.old`).
pub fn cleanup_old_exe(paths: &Paths) {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::fs::remove_file(old_exe(&exe));
        let _ = std::fs::remove_file(with_suffix(&exe, ".ancien"));
    }
    let _ = std::fs::remove_file(paths.downloads().join(SETUP));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str, names: &[&str]) -> Release {
        Release {
            tag_name: tag.into(),
            body: None,
            published_at: None,
            draft: false,
            prerelease: false,
            assets: names.iter().map(|n| Asset { name: n.to_string(), size: 1, browser_download_url: String::new() }).collect(),
        }
    }

    #[test]
    fn versions_and_files() {
        let kit = release("jeu-v0.2.1", &["sha256sums.txt", "ie-recomp-kit-0.2.1-windows.zip", "ie-recomp-kit-0.2.1-linux.zip"]);
        let launcher = release("launcher-v0.1.3", &["sha256sums.txt", "ie-recomp-windows.exe", "ie-recomp-linux", SETUP]);
        assert_eq!(kit.version(), Some(semver::Version::new(0, 2, 1)));
        assert_eq!((kit.kind(), launcher.kind()), (Some(Kind::Kit), Some(Kind::Launcher)));
        assert_eq!(kit.kit_asset().unwrap().name, format!("ie-recomp-kit-0.2.1-{OS}.zip"));
        let want = if cfg!(windows) { "ie-recomp-windows.exe" } else { "ie-recomp-linux" };
        assert_eq!(launcher.launcher_asset().unwrap().name, want);
        assert_eq!(launcher.setup_asset().is_some(), cfg!(windows));
        assert!(release("launcher-v0.1.0", &["ie-recomp-windows.exe"]).setup_asset().is_none());
        // Chaque suite prend sa plus récente, même publiée avant l'autre ; « 0.10 » passe après « 0.9 ».
        let mut draft = release("jeu-v0.3.0", &[]);
        draft.draft = true;
        let list = vec![release("launcher-v0.1.10", &[]), kit.clone(), release("jeu-v0.1.9", &[]), release("launcher-v0.1.9", &[]), draft, release("other", &[])];
        assert_eq!(latest_of(&list, Kind::Kit).unwrap().tag_name, "jeu-v0.2.1");
        assert_eq!(latest_of(&list, Kind::Launcher).unwrap().tag_name, "launcher-v0.1.10");
        assert!(latest_of(&[], Kind::Kit).is_none());
        assert!(parse_version("0.1.41\n").unwrap() < parse_version("v0.1.42").unwrap());
        assert!(parse_version("abc").is_none());
    }

    /// Le numéro du launcher n'a qu'une source, Cargo.toml : si tauri.conf.json en avait un autre,
    /// le launcher publié se croirait plus vieux que sa version et se mettrait à jour en boucle.
    #[test]
    fn single_version_source() {
        let conf: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert!(conf.get("version").is_none(), "la version se change dans Cargo.toml, pas dans tauri.conf.json");
    }

    #[test]
    fn checksums() {
        let sums = "abc123  ie-recomp-kit-0.2.1-windows.zip\nDEF456 *sha256sums-other.txt\n";
        assert_eq!(expected_sum(sums, "ie-recomp-kit-0.2.1-windows.zip").as_deref(), Some("abc123"));
        assert_eq!(expected_sum(sums, "sha256sums-other.txt").as_deref(), Some("def456"));
        assert_eq!(expected_sum(sums, "absent"), None);
    }

    /// Le vrai dépôt des versions : cargo test --lib real_api -- --ignored
    #[test]
    #[ignore]
    fn real_api() {
        let list = releases().unwrap();
        eprintln!("{} versions ; kit {:?} ; launcher {:?}", list.len(), latest_of(&list, Kind::Kit).map(|r| r.tag_name), latest_of(&list, Kind::Launcher).map(|r| r.tag_name));
    }

    #[test]
    fn install_kit_and_swap_launcher() {
        let d = std::env::temp_dir().join(format!("ie-update-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let paths = Paths { data: d.join("data"), shots: d.join("shots"), local: d.join("local"), single: false };
        let make = |version: &str| {
            let zip = d.join(format!("kit-{version}.zip"));
            let mut z = zip::ZipWriter::new(std::fs::File::create(&zip).unwrap());
            let o = zip::write::SimpleFileOptions::default();
            z.add_directory("ie-recomp-kit/", o).unwrap();
            z.start_file("ie-recomp-kit/version.txt", o).unwrap();
            z.write_all(version.as_bytes()).unwrap();
            z.start_file("ie-recomp-kit/bin/dsd", o.unix_permissions(0o755)).unwrap();
            z.write_all(b"#!").unwrap();
            z.finish().unwrap();
            zip
        };
        install_kit(&paths, &make("0.2.0")).unwrap();
        assert_eq!(std::fs::read_to_string(kit_dir(&paths).join("version.txt")).unwrap(), "0.2.0");
        install_kit(&paths, &make("0.2.1")).unwrap();
        assert_eq!(std::fs::read_to_string(kit_dir(&paths).join("version.txt")).unwrap(), "0.2.1");
        assert!(kit_dir(&paths).join("bin/dsd").is_file());
        assert!(!paths.local.join("kit.old").exists() && !paths.local.join("kit.new").exists());
        // Un .zip sans version.txt : le kit en place ne bouge pas.
        let bad = d.join("bad.zip");
        let mut z = zip::ZipWriter::new(std::fs::File::create(&bad).unwrap());
        z.start_file("other.txt", zip::write::SimpleFileOptions::default()).unwrap();
        z.finish().unwrap();
        assert!(install_kit(&paths, &bad).is_err());
        assert_eq!(std::fs::read_to_string(kit_dir(&paths).join("version.txt")).unwrap(), "0.2.1");

        // Remplacer un « exe » : le nouveau prend la place, l'ancien attend à côté.
        let exe = d.join("ie-recomp.exe");
        std::fs::write(&exe, b"old").unwrap();
        let new = d.join("new.exe");
        std::fs::write(&new, b"new").unwrap();
        swap_exe(&exe, &new).unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"new");
        assert_eq!(std::fs::read(old_exe(&exe)).unwrap(), b"old");
        assert_eq!(old_exe(&exe), d.join("ie-recomp.exe.old"));
        assert!(!new.exists());
        assert_eq!(sha256_file(&exe).unwrap(), "11507a0e2f5e69d5dfa40a62a1bd7b6ee57e6bcd85c67c9b8431b36fff21c437");
        std::fs::remove_dir_all(&d).unwrap();
    }
}
