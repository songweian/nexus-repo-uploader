#[derive(Debug, Clone)]
pub struct ArtifactFileFilter {
    skip_checksums: bool,
    skip_metadata: bool,
    includes: GlobMatcher,
    excludes: GlobMatcher,
}

impl ArtifactFileFilter {
    pub fn new(
        skip_checksums: bool,
        skip_metadata: bool,
        includes: Option<&str>,
        excludes: Option<&str>,
    ) -> Self {
        Self {
            skip_checksums,
            skip_metadata,
            includes: GlobMatcher::new(includes.unwrap_or("")),
            excludes: GlobMatcher::new(excludes.unwrap_or("")),
        }
    }

    pub fn accept(&self, relative_path: &str) -> bool {
        let path = relative_path.replace('\\', "/");
        let name = file_name(&path);
        if is_junk(name) || (self.skip_checksums && is_checksum(name)) || (self.skip_metadata && is_metadata(name))
        {
            return false;
        }
        if !self.includes.is_empty() && !self.includes.matches(&path) {
            return false;
        }
        if !self.excludes.is_empty() && self.excludes.matches(&path) {
            return false;
        }
        true
    }
}

pub fn is_checksum(file_name: &str) -> bool {
    file_name.ends_with(".md5")
        || file_name.ends_with(".sha1")
        || file_name.ends_with(".sha256")
        || file_name.ends_with(".sha512")
}

pub fn is_metadata(file_name: &str) -> bool {
    (file_name.starts_with("maven-metadata") && file_name.ends_with(".xml"))
        || file_name == "maven-metadata-local.xml"
}

pub fn is_junk(file_name: &str) -> bool {
    file_name == "_remote.repositories"
        || file_name == "resolver-status.properties"
        || file_name.ends_with(".lastUpdated")
        || file_name == ".DS_Store"
        || (file_name.starts_with("maven-metadata") && file_name.ends_with(".properties"))
}

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

#[derive(Debug, Clone, Default)]
struct GlobMatcher {
    prefixes: Vec<String>,
    patterns: Vec<String>,
}

impl GlobMatcher {
    fn new(csv: &str) -> Self {
        let mut matcher = Self::default();
        for part in csv.split(',') {
            let raw = part.trim();
            if raw.is_empty() {
                continue;
            }
            let normalized = raw.replace('\\', "/");
            if normalized.contains('*') || normalized.contains('?') {
                matcher.patterns.push(normalized);
            } else {
                matcher.prefixes.push(normalized.trim_start_matches('/').to_string());
            }
        }
        matcher
    }

    fn is_empty(&self) -> bool {
        self.prefixes.is_empty() && self.patterns.is_empty()
    }

    fn matches(&self, relative_path: &str) -> bool {
        let path = relative_path.replace('\\', "/");
        for prefix in &self.prefixes {
            if path == *prefix || path.starts_with(&format!("{}/", prefix.trim_end_matches('/'))) {
                return true;
            }
        }
        self.patterns.iter().any(|pattern| glob_match(pattern, &path))
    }
}

fn glob_match(pattern: &str, path: &str) -> bool {
    glob_from(pattern.as_bytes(), path.as_bytes())
}

fn glob_from(pattern: &[u8], path: &[u8]) -> bool {
    if pattern.is_empty() {
        return path.is_empty();
    }
    if pattern.starts_with(b"**/") {
        return glob_from(&pattern[3..], path)
            || (!path.is_empty() && glob_from(pattern, skip_segment(path)));
    }
    if pattern.starts_with(b"**") {
        return glob_from(&pattern[2..], path)
            || (!path.is_empty() && glob_from(pattern, &path[1..]));
    }
    if pattern[0] == b'*' {
        return glob_from(&pattern[1..], path)
            || (!path.is_empty() && path[0] != b'/' && glob_from(pattern, &path[1..]));
    }
    if path.is_empty() {
        return false;
    }
    if pattern[0] == b'?' {
        return path[0] != b'/' && glob_from(&pattern[1..], &path[1..]);
    }
    pattern[0] == path[0] && glob_from(&pattern[1..], &path[1..])
}

fn skip_segment(path: &[u8]) -> &[u8] {
    match path.iter().position(|&b| b == b'/') {
        Some(idx) => &path[idx + 1..],
        None => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skips_junk_and_checksums() {
        let filter = ArtifactFileFilter::new(true, false, None, None);
        assert!(filter.accept("org/demo/1.0/demo-1.0.jar"));
        assert!(filter.accept("org/demo/maven-metadata.xml"));
        assert!(!filter.accept("org/demo/1.0/demo-1.0.jar.sha1"));
        assert!(!filter.accept("org/demo/1.0/_remote.repositories"));
        assert!(!filter.accept("org/demo/1.0/demo-1.0.pom.lastUpdated"));
    }

    #[test]
    fn honors_includes_and_excludes() {
        let filter = ArtifactFileFilter::new(true, false, Some("org/opengear"), Some("**/*.pom"));
        assert!(filter.accept("org/opengear/demo/1.0/demo-1.0.jar"));
        assert!(!filter.accept("org/opengear/demo/1.0/demo-1.0.pom"));
        assert!(!filter.accept("com/other/demo/1.0/demo-1.0.jar"));
    }

    #[test]
    fn glob_double_star_matches_nested_jars() {
        assert!(glob_match("**/*.jar", "org/opengear/demo/1.0/demo-1.0.jar"));
        assert!(!glob_match("**/*.jar", "org/opengear/demo/1.0/demo-1.0.pom"));
        assert!(glob_match("org/opengear/**", "org/opengear/demo/1.0/demo-1.0.jar"));
    }
}
