//! Mises à jour (feuille de route 2.3.c, fiche de décision 0005) : le kit du jeu et le launcher
//! viennent des versions (« Releases ») des dépôts privés, lues avec un jeton GitHub en lecture
//! seule que le joueur colle une fois.
//!
//! - Le **kit** (`ie2-recomp`, `ie-recomp-kit-<version>-<système>.zip`) : `dsd`, `ntr-recomp`, le
//!   runtime en C++, SDL3, les succès. Il est rangé dans `kit/` du dossier local ; changer de kit
//!   fait refaire le jeu (prepare.rs), la cartouche et le compilateur restent.
//! - Le **launcher** (`ie2-launcher`, `ie-recomp-<version>-<système>.exe`) : un seul fichier,
//!   remplacé pendant qu'il tourne (l'ancien est renommé, puis effacé au lancement suivant).
//!
//! Chaque version publie aussi `sha256sums.txt` : tout fichier téléchargé est vérifié avant usage.

use crate::paths::Paths;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub const OWNER: &str = "NassCT";
pub const KIT_REPO: &str = "ie2-recomp";
pub const LAUNCHER_REPO: &str = "ie2-launcher";
const API: &str = "https://api.github.com";
const SUMS: &str = "sha256sums.txt";

pub const OS: &str = if cfg!(windows) { "windows" } else if cfg!(target_os = "macos") { "macos" } else { "linux" };

// ---------- le jeton ----------

/// Le jeton est rangé dans le coffre du système (Gestionnaire d'identification de Windows,
/// trousseau de macOS, trousseau du noyau sous Linux), jamais dans un fichier du launcher.
fn entry() -> Result<keyring::Entry, String> {
    keyring::Entry::new("IE Recomp", "github").map_err(|e| format!("coffre du système indisponible : {e}"))
}

pub fn token() -> Option<String> {
    if let Ok(t) = std::env::var("IE_RECOMP_TOKEN") {
        return Some(t).filter(|t| !t.is_empty());
    }
    entry().ok()?.get_password().ok().filter(|t| !t.is_empty())
}

pub fn store_token(token: &str) -> Result<(), String> {
    entry()?.set_password(token).map_err(|e| format!("le jeton n'a pas pu être rangé : {e}"))
}

pub fn forget_token() -> Result<(), String> {
    match entry()?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(format!("le jeton n'a pas pu être oublié : {e}")),
    }
}

/// Un jeton a cette forme (classique `ghp_…` ou fin `github_pat_…`) : on refuse tôt un collage raté.
pub fn looks_like_token(t: &str) -> bool {
    let t = t.trim();
    (t.starts_with("github_pat_") || t.starts_with("ghp_")) && t.len() >= 36 && t.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
}

// ---------- les versions ----------

#[derive(Debug, Deserialize, Clone)]
pub struct Asset {
    pub id: u64,
    pub name: String,
    pub size: u64,
}

#[derive(Debug, Deserialize, Clone)]
pub struct Release {
    pub tag_name: String,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub published_at: Option<String>,
    pub assets: Vec<Asset>,
}

impl Release {
    /// « v0.1.42 » → 0.1.42.
    pub fn version(&self) -> Option<semver::Version> {
        parse_version(&self.tag_name)
    }

    fn asset(&self, pred: impl Fn(&str) -> bool) -> Option<&Asset> {
        self.assets.iter().find(|a| pred(&a.name))
    }

    pub fn kit_asset(&self) -> Option<&Asset> {
        self.asset(|n| n.starts_with("ie-recomp-kit-") && n.ends_with(&format!("-{OS}.zip")))
    }

    pub fn launcher_asset(&self) -> Option<&Asset> {
        let ext = if cfg!(windows) { ".exe" } else { "" };
        self.asset(|n| n.starts_with("ie-recomp-") && !n.starts_with("ie-recomp-kit-") && n.ends_with(&format!("-{OS}{ext}")))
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
fn http_error(status: reqwest::StatusCode, repo: &str) -> String {
    match status.as_u16() {
        401 => "GitHub refuse le jeton : il est faux ou a expiré".into(),
        403 => "GitHub refuse pour l'instant (trop de demandes ?) : réessaie dans un moment".into(),
        404 => format!("le jeton n'ouvre pas le dépôt {repo} : donne-lui l'accès en lecture"),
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

/// La dernière version publiée d'un dépôt (`None` : aucune encore).
pub fn latest(token: &str, repo: &str) -> Result<Option<Release>, String> {
    let r = client()?
        .get(format!("{API}/repos/{OWNER}/{repo}/releases/latest"))
        .bearer_auth(token)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .send()
        .map_err(net_error)?;
    if r.status() == reqwest::StatusCode::NOT_FOUND {
        // Pas de version, ou pas d'accès : le dépôt lui-même le dit.
        let repo_ok = client()?
            .get(format!("{API}/repos/{OWNER}/{repo}"))
            .bearer_auth(token)
            .header("Accept", "application/vnd.github+json")
            .send()
            .map_err(net_error)?
            .status()
            .is_success();
        return if repo_ok { Ok(None) } else { Err(http_error(reqwest::StatusCode::NOT_FOUND, repo)) };
    }
    if !r.status().is_success() {
        return Err(http_error(r.status(), repo));
    }
    r.json::<Release>().map(Some).map_err(|e| format!("réponse de GitHub illisible : {e}"))
}

/// Télécharge un fichier d'une version dans `dest` (écrit à côté puis renommé).
pub fn download(token: &str, repo: &str, asset: &Asset, dest: &Path, progress: &mut dyn FnMut(f64)) -> Result<(), String> {
    // GitHub renvoie vers son stockage ; reqwest ne transmet pas le jeton à un autre hôte.
    let mut r = client()?
        .get(format!("{API}/repos/{OWNER}/{repo}/releases/assets/{}", asset.id))
        .bearer_auth(token)
        .header("Accept", "application/octet-stream")
        .timeout(std::time::Duration::from_secs(600))
        .send()
        .map_err(net_error)?;
    if !r.status().is_success() {
        return Err(http_error(r.status(), repo));
    }
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let part = dest.with_extension("partiel");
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
fn fetch_checked(token: &str, repo: &str, rel: &Release, asset: &Asset, dest: &Path, progress: &mut dyn FnMut(f64)) -> Result<(), String> {
    let sums_asset = rel.asset(|n| n == SUMS).ok_or("la version n'a pas de sha256sums.txt : elle est incomplète")?;
    let sums_path = dest.with_file_name(SUMS);
    download(token, repo, sums_asset, &sums_path, &mut |_| {})?;
    let sums = std::fs::read_to_string(&sums_path).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&sums_path);
    let want = expected_sum(&sums, &asset.name).ok_or_else(|| format!("{} n'est pas dans sha256sums.txt", asset.name))?;
    download(token, repo, asset, dest, progress)?;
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
    let fresh = paths.local.join("kit.nouveau");
    let old = paths.local.join("kit.ancien");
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
pub fn update_kit(paths: &Paths, token: &str, report: &dyn Fn(Step)) -> Result<String, String> {
    report(Step { step: "chercher", progress: -1.0 });
    let rel = latest(token, KIT_REPO)?.ok_or("aucune version du jeu n'est encore publiée")?;
    let asset = rel.kit_asset().ok_or_else(|| format!("la version {} n'a pas de kit pour ce système", rel.tag_name))?.clone();
    let zip = paths.local.join("telechargements").join(&asset.name);
    fetch_checked(token, KIT_REPO, &rel, &asset, &zip, &mut |p| report(Step { step: "telecharger", progress: p }))?;
    report(Step { step: "installer", progress: -1.0 });
    install_kit(paths, &zip)?;
    let _ = std::fs::remove_file(&zip);
    Ok(rel.version().map(|v| v.to_string()).unwrap_or(rel.tag_name))
}

// ---------- le launcher ----------

/// Remplace le launcher qui tourne par la dernière version ; renvoie sa version. Il faut ensuite
/// le relancer. Sous Windows on ne peut pas écrire sur un .exe ouvert, mais on peut le renommer.
pub fn update_launcher(paths: &Paths, token: &str, report: &dyn Fn(Step)) -> Result<String, String> {
    report(Step { step: "chercher", progress: -1.0 });
    let rel = latest(token, LAUNCHER_REPO)?.ok_or("aucune version du launcher n'est encore publiée")?;
    let asset = rel.launcher_asset().ok_or_else(|| format!("la version {} n'a pas de launcher pour ce système", rel.tag_name))?.clone();
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let new = paths.local.join("telechargements").join(&asset.name);
    fetch_checked(token, LAUNCHER_REPO, &rel, &asset, &new, &mut |p| report(Step { step: "telecharger", progress: p }))?;
    report(Step { step: "installer", progress: -1.0 });
    swap_exe(&exe, &new)?;
    Ok(rel.version().map(|v| v.to_string()).unwrap_or(rel.tag_name))
}

fn old_exe(exe: &Path) -> PathBuf {
    let mut s = exe.as_os_str().to_owned();
    s.push(".ancien");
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

/// Au lancement : l'ancien launcher laissé par une mise à jour est effacé.
pub fn cleanup_old_exe() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::fs::remove_file(old_exe(&exe));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(names: &[&str]) -> Release {
        Release {
            tag_name: "v0.2.1".into(),
            body: None,
            published_at: None,
            assets: names.iter().enumerate().map(|(i, n)| Asset { id: i as u64, name: n.to_string(), size: 1 }).collect(),
        }
    }

    #[test]
    fn versions_et_fichiers() {
        let r = release(&["sha256sums.txt", "ie-recomp-kit-0.2.1-windows.zip", "ie-recomp-kit-0.2.1-linux.zip", "ie-recomp-0.2.1-windows.exe", "ie-recomp-0.2.1-linux"]);
        assert_eq!(r.version(), Some(semver::Version::new(0, 2, 1)));
        assert_eq!(r.kit_asset().unwrap().name, format!("ie-recomp-kit-0.2.1-{OS}.zip"));
        let want = if cfg!(windows) { "ie-recomp-0.2.1-windows.exe" } else { "ie-recomp-0.2.1-linux" };
        assert_eq!(r.launcher_asset().unwrap().name, want);
        assert!(parse_version("0.1.41\n").unwrap() < parse_version("v0.1.42").unwrap());
        assert!(parse_version("abc").is_none());
    }

    #[test]
    fn empreintes() {
        let sums = "abc123  ie-recomp-kit-0.2.1-windows.zip\nDEF456 *sha256sums-autre.txt\n";
        assert_eq!(expected_sum(sums, "ie-recomp-kit-0.2.1-windows.zip").as_deref(), Some("abc123"));
        assert_eq!(expected_sum(sums, "sha256sums-autre.txt").as_deref(), Some("def456"));
        assert_eq!(expected_sum(sums, "absent"), None);
        assert!(looks_like_token(&format!("github_pat_{}", "A1b2".repeat(20))));
        assert!(looks_like_token(&format!("ghp_{}", "x".repeat(36))));
        assert!(!looks_like_token("bonjour"));
        assert!(!looks_like_token(&format!("ghp_{} ", "x y".repeat(20))));
    }

    /// L'API de GitHub pour de vrai : IE_RECOMP_TOKEN=… cargo test --lib vraie_api -- --ignored
    #[test]
    #[ignore]
    fn vraie_api() {
        let token = token().expect("IE_RECOMP_TOKEN");
        for repo in [KIT_REPO, LAUNCHER_REPO] {
            let r = latest(&token, repo);
            eprintln!("{repo} : {:?}", r.as_ref().map(|o| o.as_ref().map(|r| (&r.tag_name, r.assets.len()))));
            assert!(r.is_ok());
        }
    }

    #[test]
    fn ranger_le_kit_et_remplacer_le_launcher() {
        let d = std::env::temp_dir().join(format!("ie-maj-{}", std::process::id()));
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
        assert!(!paths.local.join("kit.ancien").exists() && !paths.local.join("kit.nouveau").exists());
        // Un .zip sans version.txt : le kit en place ne bouge pas.
        let bad = d.join("mauvais.zip");
        let mut z = zip::ZipWriter::new(std::fs::File::create(&bad).unwrap());
        z.start_file("autre.txt", zip::write::SimpleFileOptions::default()).unwrap();
        z.finish().unwrap();
        assert!(install_kit(&paths, &bad).is_err());
        assert_eq!(std::fs::read_to_string(kit_dir(&paths).join("version.txt")).unwrap(), "0.2.1");

        // Remplacer un « exe » : le nouveau prend la place, l'ancien attend à côté.
        let exe = d.join("ie-recomp.exe");
        std::fs::write(&exe, b"ancien").unwrap();
        let new = d.join("neuf.exe");
        std::fs::write(&new, b"neuf").unwrap();
        swap_exe(&exe, &new).unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"neuf");
        assert_eq!(std::fs::read(old_exe(&exe)).unwrap(), b"ancien");
        assert!(!new.exists());
        assert_eq!(sha256_file(&exe).unwrap(), "a0ad1f02374f9314a7bee2f6e82e44a2e414e0a635f5966f623f737b368f6814");
        std::fs::remove_dir_all(&d).unwrap();
    }
}
