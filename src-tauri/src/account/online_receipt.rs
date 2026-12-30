//! Receipt checks for the server-authoritative online DS save. A successful
//! HTTP status alone does not confirm the stored or downloaded bytes.

pub(super) const ONLINE_SAVE_BYTES: usize = 64 * 1024;

/// The PUT result is only version, SHA and a small summary. This also caps
/// errors from that endpoint; the GET binary endpoint has its own exact cap.
pub(super) const ONLINE_RECEIPT_JSON_BYTES: usize = 16 * 1024;

#[derive(Debug)]
pub(super) enum ReceiptBodyError {
    TooLarge,
    Read(std::io::Error),
}

/// Content-Length is only an optional early rejection. Independently read
/// no more than max+1 bytes from the decoded response stream, including
/// absent, false, chunked or compressed length declarations. Do not retain
/// a partial body on failure.
pub(super) fn read_receipt_body(
    mut reader: impl std::io::Read,
    declared: Option<u64>,
    max: usize,
) -> Result<Vec<u8>, ReceiptBodyError> {
    if declared.is_some_and(|n| n > max as u64) {
        return Err(ReceiptBodyError::TooLarge);
    }
    let cap = max.checked_add(1).ok_or(ReceiptBodyError::TooLarge)?;
    let mut body = Vec::with_capacity(cap);
    let mut chunk = [0u8; 4096];
    while body.len() < cap {
        let want = (cap - body.len()).min(chunk.len());
        match reader.read(&mut chunk[..want]) {
            Ok(0) => break,
            Ok(n) => body.extend_from_slice(&chunk[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(ReceiptBodyError::Read(e)),
        }
    }
    if body.len() > max { Err(ReceiptBodyError::TooLarge) } else { Ok(body) }
}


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
    fn response_cap_never_trusts_declared_length_or_reads_more_than_max_plus_one() {
        struct Counted { left: usize, read: usize }
        impl std::io::Read for Counted {
            fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
                let n = self.left.min(out.len()).min(777); // fragmented replies
                out[..n].fill(0x51);
                self.left -= n;
                self.read += n;
                Ok(n)
            }
        }
        for max in [ONLINE_SAVE_BYTES, ONLINE_RECEIPT_JSON_BYTES] {
            for declared in [None, Some(0), Some(1), Some(max as u64)] {
                let mut stream = Counted { left: max * 20, read: 0 };
                assert!(matches!(read_receipt_body(&mut stream, declared, max), Err(ReceiptBodyError::TooLarge)));
                assert_eq!(stream.read, max + 1);
            }
            let mut stream = Counted { left: 1, read: 0 };
            assert!(matches!(read_receipt_body(&mut stream, Some(max as u64 + 1), max), Err(ReceiptBodyError::TooLarge)));
            assert_eq!(stream.read, 0);
            let mut exact = Counted { left: max, read: 0 };
            assert_eq!(read_receipt_body(&mut exact, None, max).unwrap().len(), max);
            assert_eq!(exact.read, max);
            let mut short = Counted { left: 3, read: 0 };
            assert_eq!(read_receipt_body(&mut short, Some(max as u64), max).unwrap(), vec![0x51; 3]);
        }
    }

    #[test]
    fn response_read_error_is_not_a_successful_empty_or_partial_receipt() {
        struct Broken(bool);
        impl std::io::Read for Broken {
            fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
                if self.0 { return Err(std::io::ErrorKind::TimedOut.into()); }
                self.0 = true;
                out[0] = 0x7b;
                Ok(1)
            }
        }
        assert!(matches!(read_receipt_body(Broken(false), None, ONLINE_RECEIPT_JSON_BYTES),
            Err(ReceiptBodyError::Read(e)) if e.kind() == std::io::ErrorKind::TimedOut));
    }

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
