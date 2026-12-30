//! Versioned byte-identity manifest for local safety copies.
//!
//! This detects incomplete or damaged backup contents; it is not a signature.
//! Legacy copies (including the old constant v1 marker) remain restorable,
//! but cannot establish that an optional sidecar was intentionally absent.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs::{self, File}, io::{self, Read}, path::{Component, Path, PathBuf}};

const LEGACY_MARKER: &[u8] = b"ie-recomp-backup-bundle-v1";
const VERSION: u8 = 2;
const MAX_MANIFEST_BYTES: usize = 4 * 1024 * 1024;
const MAX_LOCAL_BYTES: usize = 4 * 1024 * 1024;
const MAX_ENTRIES: usize = 16384;

pub(super) type Sidecars<'a> = Vec<(&'a str, Option<Vec<u8>>)>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Identity { bytes: u64, sha256: String }

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Primary {
    Save { file: Identity },
    Directory { files: BTreeMap<String, Identity> },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Manifest {
    version: u8,
    primary: Primary,
    // All supported siblings are present as keys. `null` explicitly means
    // absent rather than omitted by an old backup format.
    sidecars: BTreeMap<String, Option<Identity>>,
}

fn invalid(detail: &str) -> io::Error { io::Error::other(detail.to_owned()) }

fn read_bounded(path: &Path, limit: usize) -> io::Result<Option<Vec<u8>>> {
    let meta = match path.symlink_metadata() {
        Ok(m) if m.file_type().is_file() => m,
        Ok(_) => return Err(invalid("Backup entry is not a regular file")),
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    if meta.len() > limit as u64 { return Err(invalid("Backup file exceeds its read limit")); }
    let file = File::open(path)?;
    let opened = file.metadata()?;
    if !opened.is_file() || opened.len() > limit as u64 { return Err(invalid("Backup file is too large or changed during read")); }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    file.take(limit as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > limit { return Err(invalid("Backup file exceeds its read limit")); }
    Ok(Some(bytes))
}

/// The local save import cap is 4 MiB (cloud saves are strictly 64 KiB).
/// Preserve oversized/corrupt originals in place instead of allocating an
/// unbounded buffer or acknowledging an incomplete backup.
pub(super) fn optional_regular(path: &Path) -> io::Result<Option<Vec<u8>>> {
    read_bounded(path, MAX_LOCAL_BYTES)
}

pub(super) fn sibling_snapshot<'a>(from: &Path, extensions: &[&'a str]) -> io::Result<Sidecars<'a>> {
    extensions.iter().map(|&ext| optional_regular(&from.with_extension(ext)).map(|b| (ext, b))).collect()
}

fn identity(bytes: &[u8]) -> Identity {
    Identity { bytes: bytes.len() as u64, sha256: format!("{:x}", Sha256::digest(bytes)) }
}

fn file_identity(path: &Path) -> io::Result<Identity> {
    let before = path.symlink_metadata()?;
    if !before.file_type().is_file() { return Err(invalid("Backup entry is not a regular file")); }
    let mut file = File::open(path)?;
    let opened = file.metadata()?;
    if !opened.is_file() || opened.len() != before.len() { return Err(invalid("Backup entry changed during read")); }
    let mut digest = Sha256::new();
    let mut total = 0u64;
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 { break; }
        total = total.checked_add(n as u64).ok_or_else(|| invalid("Backup file is too large"))?;
        if total > before.len() { return Err(invalid("Backup entry grew during read")); }
        digest.update(&buf[..n]);
    }
    if total != before.len() || file.metadata()?.len() != total {
        return Err(invalid("Backup entry changed during read"));
    }
    Ok(Identity { bytes: total, sha256: format!("{:x}", digest.finalize()) })
}

/// A complete 3DS folder scan cannot silently skip an unreadable entry or
/// follow a symlink outside the save. The bounded entry count also protects
/// an incomplete or externally changed folder from unbounded manifest work.
pub(super) fn dir_files(root: &Path) -> io::Result<Vec<PathBuf>> {
    if !root.symlink_metadata()?.file_type().is_dir() { return Err(invalid("Backup folder is not a regular directory")); }
    let mut files = Vec::new();
    let mut todo = vec![PathBuf::new()];
    let mut entries = 0usize;
    while let Some(rel) = todo.pop() {
        let dir = root.join(&rel);
        if !dir.symlink_metadata()?.file_type().is_dir() { return Err(invalid("Backup directory changed during scan")); }
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            entries += 1;
            if entries > MAX_ENTRIES { return Err(invalid("Too many files in backup folder")); }
            let child = rel.join(entry.file_name());
            // Manifest keys use portable forward-slash relative paths.
            portable_path(&child)?;
            let kind = entry.file_type()?;
            if kind.is_dir() { todo.push(child); }
            else if kind.is_file() { files.push(child); }
            else { return Err(invalid("Backup folder contains a link or special file")); }
        }
    }
    files.sort();
    Ok(files)
}

fn portable_path(path: &Path) -> io::Result<String> {
    let parts: Option<Vec<_>> = path.components().map(|component| match component {
        Component::Normal(name) => name.to_str().filter(|s| !s.contains('\\')),
        _ => None,
    }).collect();
    let parts = parts.ok_or_else(|| invalid("Invalid backup relative path"))?;
    let name = parts.join("/");
    if name.is_empty() || name.len() > 4096 { return Err(invalid("Invalid backup relative path")); }
    Ok(name)
}

fn sidecar_ids(sidecars: &[(&str, Option<Vec<u8>>)]) -> BTreeMap<String, Option<Identity>> {
    sidecars.iter().map(|(ext, bytes)| (ext.to_string(), bytes.as_deref().map(identity))).collect()
}

pub(super) fn for_save(bytes: &[u8], sidecars: &[(&str, Option<Vec<u8>>)]) -> Manifest {
    Manifest { version: VERSION, primary: Primary::Save { file: identity(bytes) }, sidecars: sidecar_ids(sidecars) }
}

pub(super) fn for_dir(dir: &Path, sidecars: &[(&str, Option<Vec<u8>>)]) -> io::Result<Manifest> {
    let mut files = BTreeMap::new();
    for rel in dir_files(dir)? {
        files.insert(portable_path(&rel)?, file_identity(&dir.join(rel))?);
    }
    Ok(Manifest { version: VERSION, primary: Primary::Directory { files }, sidecars: sidecar_ids(sidecars) })
}

impl Manifest {
    pub(super) fn is_empty_directory(&self) -> bool {
        matches!(&self.primary, Primary::Directory { files } if files.is_empty())
    }
}

/// A missing marker and the exact historic v1 marker identify an unchecked
/// legacy backup. An unreadable, malformed or unsupported manifest is an
/// error, not permission to fall back to legacy absence semantics.
pub(super) fn read(copy: &Path) -> io::Result<Option<Manifest>> {
    let Some(bytes) = read_bounded(&copy.with_extension("bundle.json"), MAX_MANIFEST_BYTES)? else { return Ok(None); };
    if bytes == LEGACY_MARKER { return Ok(None); }
    let manifest: Manifest = serde_json::from_slice(&bytes).map_err(io::Error::other)?;
    if manifest.version != VERSION { return Err(invalid("Unsupported backup manifest version")); }
    Ok(Some(manifest))
}

pub(super) fn check(expected: Option<&Manifest>, actual: &Manifest) -> io::Result<()> {
    if expected.is_some_and(|m| m != actual) { return Err(invalid("Safety copy checksum or file presence does not match its manifest")); }
    Ok(())
}

pub(super) fn write(copy: &Path, manifest: &Manifest) -> io::Result<()> {
    let bytes = serde_json::to_vec_pretty(manifest).map_err(io::Error::other)?;
    if bytes.len() > MAX_MANIFEST_BYTES { return Err(invalid("Backup manifest is too large")); }
    crate::paths::write_whole(&copy.with_extension("bundle.json"), bytes)
}
