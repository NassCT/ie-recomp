//! A conflict resolution is consent to a particular pair of copies, not to whichever save is
//! present later. These pure comparisons also protect against a stale or mismatched local link.

pub(super) fn reviewed_link_matches<'a>(
    links: impl Iterator<Item = (&'a str, &'a str, &'a str)>,
    expected: (&str, &str, &str),
) -> bool {
    let (group, local, remote) = expected;
    let mut matching = links.filter(|(_, l, r)| *l == local || *r == remote);
    matching.next() == Some((group, local, remote)) && matching.next().is_none()
}

pub(super) fn reviewed_sha_matches(expected: &str, actual: &str) -> bool {
    expected.len() == 64 && expected.bytes().all(|b| b.is_ascii_hexdigit()) && expected.eq_ignore_ascii_case(actual)
}

pub(super) fn reviewed_head_matches(expected: (&str, &str, i32), actual: (&str, &str, i32)) -> bool {
    expected.0 == actual.0 && reviewed_sha_matches(expected.1, actual.1) && expected.2 == actual.2
}

#[cfg(test)]
mod tests {
    use super::*;
    const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

    #[test]
    fn matching_link_is_unique_and_both_directions_agree() {
        let want = ("ie2-eu", "a.sav", "remote-a");
        assert!(reviewed_link_matches([want, ("ie1-eu", "b.sav", "remote-b")].into_iter(), want));
        assert!(!reviewed_link_matches([("ie2-eu", "a.sav", "remote-b")].into_iter(), want));
        assert!(!reviewed_link_matches([("ie2-eu", "b.sav", "remote-a")].into_iter(), want));
        assert!(!reviewed_link_matches([want, ("ie3-eu", "a.sav", "remote-b")].into_iter(), want));
        assert!(!reviewed_link_matches([want, ("ie2-eu", "b.sav", "remote-a")].into_iter(), want));
        assert!(!reviewed_link_matches(std::iter::empty(), want));
    }

    #[test]
    fn a_changed_local_checksum_is_not_the_reviewed_local_copy() {
        assert!(reviewed_sha_matches(A, A));
        assert!(reviewed_sha_matches(A, &A.to_ascii_uppercase()));
        assert!(!reviewed_sha_matches(A, B));
        assert!(!reviewed_sha_matches("", ""));
    }

    #[test]
    fn remote_version_checksum_and_sequence_must_all_match() {
        let expected = ("v1", A, 3);
        assert!(reviewed_head_matches(expected, expected));
        assert!(!reviewed_head_matches(expected, ("v2", A, 4)));
        assert!(!reviewed_head_matches(expected, ("v1", B, 3)));
        assert!(!reviewed_head_matches(expected, ("v1", A, 4)));
    }
}
