//! Receipt checks for the server-authoritative online DS save. A successful
//! HTTP status alone does not confirm the stored or downloaded bytes.

pub(super) const ONLINE_SAVE_BYTES: usize = 64 * 1024;

/// GET sends a positive X-Online-Version and a strong ETag containing the
/// SHA-256 of exactly one DS save. Check the length before computing the hash.
pub(super) fn downloaded_version(
    version: Option<&str>,
    etag: Option<&str>,
    bytes: &[u8],
    sha256: impl FnOnce(&[u8]) -> String,
) -> Option<i32> {
    if bytes.len() != ONLINE_SAVE_BYTES {
        return None;
    }
    let version = version?.trim().parse::<i32>().ok().filter(|v| *v > 0)?;
    let hash = etag?.trim().strip_prefix('"')?.strip_suffix('"')?;
    // The real server returns the stored SHA-256 as lowercase hex. A weak
    // ETag or an opaque validator is not proof of these particular bytes.
    if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
        return None;
    }
    (hash == sha256(bytes)).then_some(version)
}

/// PUT reports the exact supplied SHA-256 and either the unchanged current
/// positive version (server deduplication) or precisely the next version.
/// Never cast an untrusted JSON integer down to i32.
pub(super) fn uploaded_version(
    base: i32,
    version: Option<i64>,
    returned_sha: Option<&str>,
    supplied_sha: &str,
) -> Option<i32> {
    if base < 0 || returned_sha != Some(supplied_sha) {
        return None;
    }
    let version = i32::try_from(version?).ok().filter(|v| *v > 0)?;
    (version == base || Some(version) == base.checked_add(1)).then_some(version)
}

#[cfg(test)]
mod tests {
    use super::*;
    const SHA: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    #[test]
    fn download_checks_exact_length_strong_hash_and_positive_version() {
        let bytes = vec![0x4a; ONLINE_SAVE_BYTES]; // synthetic, not a game save
        let etag = format!("\"{SHA}\"");
        let hash = |input: &[u8]| { assert_eq!(input, bytes.as_slice()); SHA.to_string() };
        assert_eq!(downloaded_version(Some("7"), Some(&etag), &bytes, hash), Some(7));
        assert_eq!(downloaded_version(Some("2147483647"), Some(&etag), &bytes, hash), Some(i32::MAX));
        for v in [None, Some("0"), Some("-1"), Some("2147483648"), Some("1.0")] {
            assert_eq!(downloaded_version(v, Some(&etag), &bytes, |_| panic!("invalid version must fail first")), None);
        }
        let weak = format!("W/{etag}");
        let wrong = format!("\"{}\"", "a".repeat(64));
        for tag in [None, Some(SHA), Some(weak.as_str()), Some("\"opaque\"")] {
            assert_eq!(downloaded_version(Some("7"), tag, &bytes, |_| panic!("invalid ETag must fail first")), None);
        }
        assert_eq!(downloaded_version(Some("7"), Some(&wrong), &bytes, hash), None);
        assert_eq!(downloaded_version(Some("7"), Some(&etag), &bytes[..ONLINE_SAVE_BYTES - 1], |_| panic!("short body must fail before hashing")), None);
        let mut long = bytes.clone();
        long.push(0);
        assert_eq!(downloaded_version(Some("7"), Some(&etag), &long, |_| panic!("long body must fail before hashing")), None);
    }

    #[test]
    fn upload_accepts_only_the_supplied_hash_and_authoritative_version() {
        assert_eq!(uploaded_version(0, Some(1), Some(SHA), SHA), Some(1));
        assert_eq!(uploaded_version(7, Some(7), Some(SHA), SHA), Some(7)); // server deduplication
        assert_eq!(uploaded_version(7, Some(8), Some(SHA), SHA), Some(8));
        assert_eq!(uploaded_version(i32::MAX, Some(i32::MAX as i64), Some(SHA), SHA), Some(i32::MAX));
        for (base, version, received) in [
            (0, Some(0), Some(SHA)), (-1, Some(1), Some(SHA)),
            (7, Some(6), Some(SHA)), (7, Some(9), Some(SHA)),
            (7, Some(8), None), (7, Some(8), Some("wrong")),
            (7, None, Some(SHA)), (i32::MAX, Some(i32::MAX as i64 + 1), Some(SHA)),
            (7, Some(i64::MAX), Some(SHA)), (7, Some(i64::MIN), Some(SHA)),
        ] {
            assert_eq!(uploaded_version(base, version, received, SHA), None);
        }
    }
}
