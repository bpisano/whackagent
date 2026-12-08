use super::version::numbers;

/// What precedes a release's version in `git ls-remote --tags`: `refs/tags/v1.1.0`.
const TAG_PREFIX: &str = "refs/tags/v";
/// What follows an annotated tag's line pointing at its commit.
const PEELED: &str = "^{}";
/// Parts of a release's version: `1.1.0`.
const VERSION_PARTS: usize = 3;

/// The highest `vX.Y.Z` tag `listing`, from `git ls-remote --tags`, holds when `current` comes
/// before it; none when no tag is newer or reads as a release.
#[must_use]
pub fn newer_release(listing: &str, current: &str) -> Option<String> {
    let (newest, version) = listing
        .lines()
        .filter_map(|line| line.split_whitespace().nth(1)?.strip_prefix(TAG_PREFIX))
        .map(|version| version.trim_end_matches(PEELED))
        .filter_map(|version| {
            let parts = numbers(version).filter(|parts| parts.len() == VERSION_PARTS)?;
            Some((parts, version))
        })
        .max()?;
    (numbers(current)? < newest).then(|| format!("v{version}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LISTING: &str = "\
a1\trefs/tags/v1.0.0
b2\trefs/tags/v1.1.0
c3\trefs/tags/v1.1.0^{}
d4\trefs/tags/v0.42.1
";

    #[test]
    fn offers_the_highest_tag_above_the_current_version() {
        assert_eq!(newer_release(LISTING, "1.0.0"), Some("v1.1.0".to_owned()));
        assert_eq!(
            newer_release("a1\trefs/tags/v0.9.0\nb2\trefs/tags/v0.12.0\n", "0.9.0"),
            Some("v0.12.0".to_owned())
        );
    }

    #[test]
    fn offers_nothing_at_or_past_the_highest_tag() {
        assert_eq!(newer_release(LISTING, "1.1.0"), None);
        assert_eq!(newer_release(LISTING, "1.2.0"), None);
    }

    #[test]
    fn offers_nothing_without_tags() {
        assert_eq!(newer_release("", "1.0.0"), None);
    }

    #[test]
    fn skips_tags_that_are_no_release() {
        let listing = "a1\trefs/tags/v2.0\nb2\trefs/tags/latest\nc3\trefs/tags/v2.0.0-beta\n\
                       garbage\nd4\trefs/heads/v3.0.0\n";
        assert_eq!(newer_release(listing, "1.0.0"), None);
    }
}
