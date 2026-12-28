use crate::paths::trim_to_null;
use roxmltree::Document;
use std::collections::HashMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default)]
pub struct MavenSettings {
    pub local_repository: Option<PathBuf>,
    pub servers: HashMap<String, ServerCredentials>,
}

#[derive(Debug, Clone, Default)]
pub struct ServerCredentials {
    pub username: Option<String>,
    pub password: Option<String>,
}

pub fn default_settings_path() -> PathBuf {
    home_dir().join(".m2").join("settings.xml")
}

pub fn default_local_repository() -> PathBuf {
    home_dir().join(".m2").join("repository")
}

pub fn home_dir() -> PathBuf {
    env::var_os("HOME")
        .or_else(|| env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn load_settings(path: &Path) -> Result<MavenSettings, String> {
    if !path.exists() {
        return Ok(MavenSettings::default());
    }
    let xml = fs::read_to_string(path)
        .map_err(|e| format!("failed to read Maven settings {}: {e}", path.display()))?;
    parse_settings(&xml)
}

pub fn parse_settings(xml: &str) -> Result<MavenSettings, String> {
    let doc = Document::parse(xml).map_err(|e| format!("invalid Maven settings.xml: {e}"))?;
    let root = doc.root_element();
    let mut settings = MavenSettings::default();

    if let Some(local) = child_text(root, "localRepository") {
        let interpolated = interpolate(&local);
        if !interpolated.is_empty() {
            settings.local_repository = Some(PathBuf::from(interpolated));
        }
    }

    if let Some(servers) = root.children().find(|n| n.has_tag_name("servers")) {
        for server in servers.children().filter(|n| n.has_tag_name("server")) {
            let Some(id) = child_text(server, "id") else {
                continue;
            };
            let id = interpolate(&id);
            if id.is_empty() {
                continue;
            }
            settings.servers.insert(
                id,
                ServerCredentials {
                    username: child_text(server, "username").map(|v| interpolate(&v)),
                    password: child_text(server, "password").map(|v| interpolate(&v)),
                },
            );
        }
    }
    Ok(settings)
}

fn child_text(node: roxmltree::Node<'_, '_>, tag: &str) -> Option<String> {
    node.children()
        .find(|n| n.has_tag_name(tag))
        .and_then(|n| n.text())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub fn interpolate(value: &str) -> String {
    let mut out = String::new();
    let chars: Vec<char> = value.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '$' && i + 1 < chars.len() && chars[i + 1] == '{' {
            if let Some(end) = chars[i + 2..].iter().position(|&c| c == '}') {
                let key: String = chars[i + 2..i + 2 + end].iter().collect();
                out.push_str(&resolve_property(&key));
                i += end + 3;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn resolve_property(key: &str) -> String {
    if let Some(name) = key.strip_prefix("env.") {
        return env::var(name).unwrap_or_default();
    }
    env::var(key).unwrap_or_default()
}

pub fn warn_if_encrypted(password: Option<&str>) -> Option<String> {
    let password = trim_to_null(password)?;
    if password.starts_with('{') && password.ends_with('}') {
        Some("Maven settings.xml contains an encrypted password; pass --password or use an environment variable".to_string())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_local_repository_and_servers() {
        let xml = r#"
        <settings>
          <localRepository>/tmp/offline-repo</localRepository>
          <servers>
            <server>
              <id>nexus</id>
              <username>admin</username>
              <password>secret</password>
            </server>
          </servers>
        </settings>
        "#;
        let settings = parse_settings(xml).unwrap();
        assert_eq!(
            settings.local_repository.as_deref(),
            Some(Path::new("/tmp/offline-repo"))
        );
        let server = settings.servers.get("nexus").unwrap();
        assert_eq!(server.username.as_deref(), Some("admin"));
        assert_eq!(server.password.as_deref(), Some("secret"));
    }

    #[test]
    fn interpolates_env_placeholders() {
        env::set_var("NRU_TEST_USER", "from-env");
        assert_eq!(interpolate("${env.NRU_TEST_USER}"), "from-env");
    }
}
