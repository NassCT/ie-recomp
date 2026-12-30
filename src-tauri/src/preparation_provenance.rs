//! Small, pure adapter contract for Android preparation provenance. The native
//! store is authoritative; this layer never infers compatibility or success
//! from an origin label or from a previously installed working module.

pub(crate) fn origin(value: &str) -> &'static str {
    match value {
        "current" => "current",
        "different" => "different",
        _ => "unknown",
    }
}

fn edition(code: &str) -> bool {
    code.len() == 4 && code.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
}

pub(crate) fn valid_reprepare_request(selected: &str, confirmed: &str, any: bool) -> bool {
    !any && edition(confirmed) && selected == confirmed
}

/// Only a native verified commit for the exact accepted edition is success.
/// A compatible older module, native DONE alone, or a stale result isn't.
pub(crate) fn committed_edition<'a>(expected: Option<&str>, committed: Option<&'a str>) -> Option<&'a str> {
    let code = committed.filter(|code| edition(code))?;
    expected.is_none_or(|expected| expected == code).then_some(code)
}

pub(crate) fn commit_error(error: Option<&str>) -> Option<&'static str> {
    match error? {
        "prepare.reprepareRequired" => Some("prepare.reprepareRequired"),
        "prepare.reprepareConfirmAgain" => Some("prepare.reprepareConfirmAgain"),
        "prepare.mobileInterrupted" => Some("prepare.mobileInterrupted"),
        "prepare.mobileInstallFailed" => Some("prepare.mobileInstallFailed"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_known_origin_labels_and_no_compatibility_inference() {
        assert_eq!(origin("current"), "current");
        assert_eq!(origin("different"), "different");
        assert_eq!(origin(""), "unknown");
        assert_eq!(origin("incompatible"), "unknown");
        assert_eq!(origin("unknown"), "unknown");
    }
    #[test]
    fn confirmation_is_bound_to_the_actual_selected_edition() {
        assert!(valid_reprepare_request("AXGP", "AXGP", false));
        assert!(valid_reprepare_request("BEEF", "BEEF", false));
        assert!(!valid_reprepare_request("AXGP", "AXGZ", false));
        assert!(!valid_reprepare_request("BEEF", "BEBF", false));
        assert!(!valid_reprepare_request("BEEF", "BEEF", true));
        assert!(!valid_reprepare_request("../x", "../x", false));
    }
    #[test]
    fn ready_requires_native_commit_proof_even_when_old_module_works() {
        assert_eq!(committed_edition(Some("AXGP"), None), None);
        assert_eq!(committed_edition(Some("AXGP"), Some("AXGZ")), None);
        assert_eq!(committed_edition(Some("AXGP"), Some("AXGP")), Some("AXGP"));
        assert_eq!(committed_edition(None, Some("BEEF")), Some("BEEF"));
        assert_eq!(committed_edition(None, Some("../x")), None);
        assert_eq!(commit_error(Some("prepare.reprepareConfirmAgain")), Some("prepare.reprepareConfirmAgain"));
        assert_eq!(commit_error(Some("arbitrary")), None);
    }
}
