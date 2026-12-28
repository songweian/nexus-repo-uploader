pub fn resolve_base_url(
    repository_url: Option<&str>,
    nexus_url: Option<&str>,
    repository: Option<&str>,
    nexus_version: Option<&str>,
) -> Result<String, String> {
    if let Some(explicit) = trim_to_null(repository_url) {
        return Ok(strip_trailing_slash(explicit).to_string());
    }

    let base = trim_to_null(nexus_url)
        .ok_or_else(|| "either repository_url or nexus_url must be provided".to_string())?;
    let repo = trim_to_null(repository)
        .ok_or_else(|| "repository is required when repository_url is not set".to_string())?;
    let version = trim_to_null(nexus_version).unwrap_or("3");
    let base = strip_trailing_slash(base);
    let repo = strip_trailing_slash(repo.trim_start_matches('/'));
    match version {
        "2" => Ok(format!("{base}/content/repositories/{repo}")),
        "3" => Ok(format!("{base}/repository/{repo}")),
        other => Err(format!("unsupported nexus_version: {other} (expected 2 or 3)")),
    }
}

pub fn artifact_url(base_url: &str, relative_path: &str) -> String {
    format!(
        "{}/{}",
        strip_trailing_slash(base_url),
        encode_path(relative_path.replace('\\', "/").trim_start_matches('/'))
    )
}

pub fn encode_path(path: &str) -> String {
    path.split('/')
        .map(encode_segment)
        .collect::<Vec<_>>()
        .join("/")
}

fn encode_segment(segment: &str) -> String {
    let mut out = String::new();
    for &b in segment.as_bytes() {
        if is_unreserved(b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn is_unreserved(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~')
}

pub fn trim_to_null(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|v| !v.is_empty())
}

pub fn strip_trailing_slash(value: &str) -> &str {
    value.trim_end_matches('/')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_nexus3_url() {
        let base = resolve_base_url(None, Some("http://localhost:8081/"), Some("maven-releases"), Some("3"))
            .unwrap();
        assert_eq!(base, "http://localhost:8081/repository/maven-releases");
        assert_eq!(
            artifact_url(&base, "org/demo/1.0/demo-1.0.jar"),
            "http://localhost:8081/repository/maven-releases/org/demo/1.0/demo-1.0.jar"
        );
    }

    #[test]
    fn builds_nexus2_url() {
        let base = resolve_base_url(None, Some("http://localhost:8081"), Some("releases"), Some("2")).unwrap();
        assert_eq!(base, "http://localhost:8081/content/repositories/releases");
    }

    #[test]
    fn prefers_explicit_repository_url() {
        let base = resolve_base_url(
            Some("https://repo.example.com/maven/"),
            Some("http://ignored"),
            Some("ignored"),
            Some("3"),
        )
        .unwrap();
        assert_eq!(base, "https://repo.example.com/maven");
    }
}
