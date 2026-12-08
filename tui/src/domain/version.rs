use std::cmp::Ordering;

/// Whether `version` comes before `other`: number by number, else as different strings.
pub(super) fn is_older(version: &str, other: &str) -> bool {
    match (numbers(version), numbers(other)) {
        (Some(version), Some(other)) => version.cmp(&other) == Ordering::Less,
        _ => version != other,
    }
}

/// `0.42.1` → `[0, 42, 1]`, none when a part is no number.
pub(super) fn numbers(version: &str) -> Option<Vec<u64>> {
    version.split('.').map(|part| part.parse().ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions_number_by_number() {
        assert!(is_older("0.9.0", "0.12.0"));
        assert!(is_older("0.41.0", "0.42.1"));
        assert!(!is_older("0.42.1", "0.42.1"));
        assert!(!is_older("0.43.0", "0.42.1"));
        assert!(is_older("dev", "0.42.1"));
    }
}
