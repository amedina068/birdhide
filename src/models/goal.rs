use laravel::model::model;

/// A page goal. Custom events are goals with no setup, so only pages have a row.
#[model]
pub struct Goal {
    pub id: i64,
    pub site_id: i64,
    /// A path, where `*` matches any text.
    pub path: String,
}

/// The name of a page goal starts with this text, as in Plausible.
pub const VISIT_PREFIX: &str = "Visit ";

/// The path of a page goal name such as `Visit /thanks`, or `None` for a custom event.
pub fn visited_path(goal: &str) -> Option<&str> {
    goal.strip_prefix(VISIT_PREFIX).filter(|path| path.starts_with('/'))
}

/// A SQLite `GLOB` pattern in which only `*` is special.
pub fn glob(path: &str) -> String {
    path.replace('[', "[[]").replace('?', "[?]")
}

/// Compares as SQLite `GLOB` does with the pattern of [`glob`].
pub fn matches(pattern: &str, path: &str) -> bool {
    let Some((prefix, mut rest)) = pattern.split_once('*') else {
        return pattern == path;
    };
    let Some(mut path) = path.strip_prefix(prefix) else {
        return false;
    };
    while let Some((part, after)) = rest.split_once('*') {
        let Some(index) = path.find(part) else {
            return false;
        };
        path = &path[index + part.len()..];
        rest = after;
    }

    path.ends_with(rest)
}

#[cfg(test)]
mod tests {
    use super::matches;

    #[test]
    fn a_star_matches_any_text() {
        assert!(matches("/thanks", "/thanks"));
        assert!(matches("/blog/*", "/blog/a/b"));
        assert!(matches("/*/checkout/*", "/mx/checkout/1"));
        assert!(!matches("/thanks", "/thanks/1"));
        assert!(!matches("/blog/*", "/shop"));
        assert!(!matches("/a*a", "/a"));
    }
}
