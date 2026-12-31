//! The changes of the editor's and the randomizer's mods as `data.json` (engine docs/modding/MODS.md): only the
//! fields that change, row by row, so that they add up with a translation's own tables. A `.bps` makes the whole
//! file again: the last of two mods took the other's texts or values away.

use serde_json::{json, Map, Value};
use std::ops::Range;
use std::path::Path;

pub const FILE: &str = "data.json";
/// The first DS kit whose games read `data.json`; the ones before ignore it without a word.
const FIRST_KIT: (u64, u64, u64) = (0, 1, 65);

/// A table of rows of the same size. A field is written whole: half of a name or of a number, over another mod's,
/// would make a value nobody chose.
pub struct Table<'a> {
    /// Its path in the cartridge.
    pub path: String,
    pub size: usize,
    /// Bytes before the first row.
    pub start: usize,
    /// Places of a row that are one field: names, 32-bit values.
    pub whole: Vec<Range<usize>>,
    /// Places of a row whose fields are single bytes; the rest is made of 16-bit fields.
    pub bytes: Vec<Range<usize>>,
    pub before: &'a [u8],
    pub after: &'a [u8],
}

impl Table<'_> {
    fn field(&self, at: usize) -> Range<usize> {
        if let Some(r) = self.whole.iter().find(|r| r.contains(&at)) {
            return r.clone();
        }
        if self.bytes.iter().any(|r| r.contains(&at)) {
            return at..at + 1;
        }
        let even = at & !1;
        even..(even + 2).min(self.size)
    }

    fn rows(&self) -> Map<String, Value> {
        let mut rows = Map::new();
        let (before, after) = (&self.before[self.start..], &self.after[self.start..]);
        for (id, (old, new)) in before.chunks_exact(self.size).zip(after.chunks_exact(self.size)).enumerate() {
            let (mut set, mut at) = (Map::new(), 0);
            while at < self.size {
                let field = self.field(at);
                let value = &new[field.clone()];
                if old[field.clone()] != *value {
                    let (kind, value) = match *value {
                        [a] => ("u8", json!(a)),
                        [a, b] => ("u16", json!(u16::from_le_bytes([a, b]))),
                        [a, b, c, d] => ("u32", json!(u32::from_le_bytes([a, b, c, d]))),
                        _ => ("hex", json!(value.iter().map(|b| format!("{b:02x}")).collect::<String>())),
                    };
                    set.insert(format!("0x{:02X}:{kind}", field.start), value);
                }
                at = field.end;
            }
            if !set.is_empty() {
                rows.insert(id.to_string(), json!({ "set": set }));
            }
        }
        rows
    }
}

/// The `data.json` of the tables that change; None when nothing does.
pub fn document(tables: &[Table]) -> Option<Vec<u8>> {
    let mut out = Map::new();
    for t in tables.iter().filter(|t| t.before != t.after) {
        let mut table = json!({ "size": t.size, "rows": t.rows() });
        if t.start > 0 {
            table["start"] = json!(t.start);
        }
        out.insert(t.path.clone(), table);
    }
    (!out.is_empty()).then(|| serde_json::to_vec(&json!({ "format": 2, "tables": out })).expect("plain JSON"))
}

/// Whether the games made with this kit read `data.json`. Without a kit to ask, the next one will.
pub fn read_by_kit(sdk: &Path) -> bool {
    crate::updates::parse_version(&crate::prepare::read(&sdk.join("version.txt"))).is_none_or(|v| (v.major, v.minor, v.patch) >= FIRST_KIT)
}

/// The tables of a `data.json` written over `file`, as the engine does (runtime/src/mod_data.cpp).
#[cfg(test)]
pub(crate) fn applied(document: &[u8], path: &str, file: &[u8]) -> Vec<u8> {
    let mut out = file.to_vec();
    let doc: Value = serde_json::from_slice(document).unwrap();
    let table = &doc["tables"][path];
    let (size, start) = (table["size"].as_u64().unwrap_or(0) as usize, table["start"].as_u64().unwrap_or(0) as usize);
    for (row, change) in table["rows"].as_object().into_iter().flatten() {
        for (field, value) in change["set"].as_object().unwrap() {
            let (at, kind) = field.strip_prefix("0x").unwrap().split_once(':').unwrap();
            let at = start + row.parse::<usize>().unwrap() * size + usize::from_str_radix(at, 16).unwrap();
            let bytes: Vec<u8> = match kind {
                "hex" => value.as_str().unwrap().as_bytes().chunks(2).map(|h| u8::from_str_radix(std::str::from_utf8(h).unwrap(), 16).unwrap()).collect(),
                kind => value.as_u64().unwrap().to_le_bytes()[..kind[1..].parse::<usize>().unwrap() / 8].to_vec(),
            };
            out[at..at + bytes.len()].copy_from_slice(&bytes);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_fields_only() {
        let before = [0u8; 4 + 2 * 12];
        let mut after = before;
        after[4 + 12 + 1] = 5; // inside the name
        after[4 + 12 + 6] = 1; // half of a 16-bit field
        after[4 + 12 + 9] = 7; // a byte of its own
        let table = |after| Table { path: "t".into(), size: 12, start: 4, whole: vec![0..6], bytes: vec![8..12], before: &before, after };
        let doc = document(&[table(&after)]).unwrap();
        let v: Value = serde_json::from_slice(&doc).unwrap();
        assert_eq!(v["tables"]["t"], json!({ "size": 12, "start": 4, "rows": { "1": { "set": { "0x00:hex": "000500000000", "0x06:u16": 1, "0x09:u8": 7 } } } }));
        assert_eq!(applied(&doc, "t", &before), after);
        assert!(document(&[table(&before)]).is_none());
    }

    #[test]
    fn kits_that_read_it() {
        let dir = std::env::temp_dir().join(format!("ie-rows-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for (version, reads) in [("0.1.64", false), ("0.1.65", true), ("0.2.0", true)] {
            std::fs::write(dir.join("version.txt"), version).unwrap();
            assert_eq!(read_by_kit(&dir), reads, "{version}");
        }
        let _ = std::fs::remove_dir_all(&dir);
        assert!(read_by_kit(&dir), "no kit yet");
    }
}
