//! Pure validation of native measured preparation units. No weighted phase
//! inference, estimate, ETA or compatibility decision belongs here.

const MAX_SAFE_JSON_INTEGER: u64 = 9_007_199_254_740_991;

pub(crate) fn stage_label(stage: Option<u8>) -> Option<&'static str> {
    match stage? {
        0 => Some("read"),
        1 => Some("recompile"),
        2 => Some("compile"),
        3 => Some("link"),
        4 => Some("done"), // existing UI says finalizing, not installed
        _ => None,
    }
}

pub(crate) fn duration_ms(value: Option<u64>) -> Option<u64> {
    value.filter(|value| *value <= MAX_SAFE_JSON_INTEGER)
}

pub(crate) fn valid_compile(
    stage: Option<u8>, attempt: u8, completed: u32, total: u32, reused: u32,
    bytes_done: u64, bytes_total: u64,
) -> bool {
    stage == Some(2) && (1..=2).contains(&attempt) && total > 0 && total <= i32::MAX as u32
        && completed <= total && reused <= completed
        && bytes_done <= bytes_total && bytes_total <= MAX_SAFE_JSON_INTEGER
        && (completed != 0 || bytes_done == 0) && (completed != total || bytes_done == bytes_total)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_stage_or_unknown_never_weighted_bucket() {
        assert_eq!(stage_label(None), None);
        assert_eq!(stage_label(Some(255)), None);
        assert_eq!(stage_label(Some(0)), Some("read"));
        assert_eq!(stage_label(Some(1)), Some("recompile"));
        assert_eq!(stage_label(Some(2)), Some("compile"));
        assert_eq!(stage_label(Some(3)), Some("link"));
        assert_eq!(stage_label(Some(4)), Some("done"));
    }
    #[test]
    fn exact_compile_only_with_consistent_safe_denominator() {
        assert!(valid_compile(Some(2), 1, 0, 4, 0, 0, 800));
        assert!(valid_compile(Some(2), 1, 2, 4, 1, 300, 800));
        assert!(valid_compile(Some(2), 2, 0, 4, 0, 0, 800));
        assert!(valid_compile(Some(2), 2, 4, 4, 0, 800, 800));
        assert!(valid_compile(Some(2), 1, 1, 1, 0, 0, 0));
        assert!(!valid_compile(None, 1, 2, 4, 1, 300, 800));
        assert!(!valid_compile(Some(3), 1, 2, 4, 1, 300, 800));
        assert!(!valid_compile(Some(2), 0, 2, 4, 1, 300, 800));
        assert!(!valid_compile(Some(2), 3, 2, 4, 1, 300, 800));
        assert!(!valid_compile(Some(2), 1, 5, 4, 1, 300, 800));
        assert!(!valid_compile(Some(2), 1, 2, 4, 3, 300, 800));
        assert!(!valid_compile(Some(2), 1, 2, 4, 1, 801, 800));
        assert!(!valid_compile(Some(2), 1, 4, 4, 1, 799, 800));
        assert!(!valid_compile(Some(2), 1, 0, 4, 0, 1, 800));
        assert!(!valid_compile(Some(2), 1, 0, 0, 0, 0, 0));
        assert!(!valid_compile(Some(2), 1, 0, u32::MAX, 0, 0, 800));
        assert!(!valid_compile(Some(2), 1, 0, 4, 0, 0, MAX_SAFE_JSON_INTEGER + 1));
    }
    #[test]
    fn duration_optional_safe_integer() {
        assert_eq!(duration_ms(None), None);
        assert_eq!(duration_ms(Some(0)), Some(0));
        assert_eq!(duration_ms(Some(1234)), Some(1234));
        assert_eq!(duration_ms(Some(MAX_SAFE_JSON_INTEGER + 1)), None);
        assert_eq!(duration_ms(Some(u64::MAX)), None);
    }
}
