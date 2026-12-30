//! A sync point describes the whole version, not just the gameplay save.
//! Missing sidecars are meaningful. Changes on both sides are never merged
//! automatically, even if they affect different sidecars.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct BundleHashes {
    pub sav: Option<String>,
    pub achievements: Option<String>,
    pub label: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Divergence { Synced, LocalAhead, RemoteAhead, Conflict }

pub(super) fn compare(base: &BundleHashes, local: &BundleHashes, remote: &BundleHashes) -> Divergence {
    if local == remote { return Divergence::Synced; }
    match (local != base, remote != base) {
        (true, false) => Divergence::LocalAhead,
        (false, true) => Divergence::RemoteAhead,
        // Different complete copies cannot both equal the base, and we must
        // never guess a merge of separately updated files.
        _ => Divergence::Conflict,
    }
}

/// Even an otherwise one-sided update needs explicit review before removing
/// an active local sidecar. A fresh download must use a genuinely free name.
pub(super) fn needs_removal_review(local: &BundleHashes, remote: &BundleHashes) -> bool {
    (local.achievements.is_some() && remote.achievements.is_none()) || (local.label.is_some() && remote.label.is_none())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn files(a: Option<&str>, l: Option<&str>) -> BundleHashes { BundleHashes { sav: Some("same-sav".into()), achievements: a.map(String::from), label: l.map(String::from) } }
    #[test]
    fn identical_sav_is_not_identical_bundle() {
        let base = files(Some("a"), Some("l"));
        let newer = files(Some("b"), Some("l"));
        assert_eq!(compare(&base, &newer, &base), Divergence::LocalAhead);
        assert_eq!(compare(&base, &base, &newer), Divergence::RemoteAhead);
        assert_eq!(compare(&base, &newer, &newer), Divergence::Synced);
        assert_eq!(compare(&base, &newer, &files(Some("a"), Some("x"))), Divergence::Conflict);
        assert_eq!(compare(&base, &files(None, Some("l")), &newer), Divergence::Conflict);
    }
    #[test]
    fn remote_absence_requires_review_before_removing_an_existing_local_sidecar() {
        let base = files(Some("a"), Some("l"));
        let removed = files(None, Some("l"));
        assert_eq!(compare(&base, &base, &removed), Divergence::RemoteAhead);
        assert!(needs_removal_review(&base, &removed));
        assert!(!needs_removal_review(&removed, &base));
        assert!(!needs_removal_review(&removed, &removed));
    }
}
