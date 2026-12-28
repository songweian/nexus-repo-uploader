use crate::cli::UploadArgs;
use crate::paths::trim_to_null;
use crate::sample::SAMPLE_CONFIG_FILE;
use crate::settings::{
    default_local_repository, default_settings_path, load_settings, warn_if_encrypted,
};
use serde::Deserialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct FileConfig {
    pub settings: Option<String>,
    pub local_repository: Option<String>,
    pub repository_url: Option<String>,
    pub nexus_url: Option<String>,
    pub repository: Option<String>,
    pub nexus_version: Option<String>,
    pub server_id: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub skip_existing: Option<bool>,
    pub dry_run: Option<bool>,
    pub skip_checksums: Option<bool>,
    pub skip_metadata: Option<bool>,
    pub fail_on_error: Option<bool>,
    pub includes: Option<String>,
    pub excludes: Option<String>,
    pub threads: Option<usize>,
    pub retries: Option<u32>,
    pub connect_timeout_ms: Option<u64>,
    pub read_timeout_ms: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct ResolvedConfig {
    pub local_repository: PathBuf,
    pub repository_url: Option<String>,
    pub nexus_url: Option<String>,
    pub repository: Option<String>,
    pub nexus_version: String,
    pub username: Option<String>,
    pub password: Option<String>,
    pub skip_existing: bool,
    pub dry_run: bool,
    pub skip_checksums: bool,
    pub skip_metadata: bool,
    pub fail_on_error: bool,
    pub includes: Option<String>,
    pub excludes: Option<String>,
    pub threads: usize,
    pub retries: u32,
    pub connect_timeout_ms: u64,
    pub read_timeout_ms: u64,
    pub settings_path: PathBuf,
    pub config_path: Option<PathBuf>,
}

pub fn load_optional_config(explicit: Option<&Path>) -> Result<(Option<PathBuf>, FileConfig), String> {
    if let Some(path) = explicit {
        return Ok((Some(path.to_path_buf()), read_config(path)?));
    }
    let cwd_config = PathBuf::from(SAMPLE_CONFIG_FILE);
    if cwd_config.exists() {
        return Ok((Some(cwd_config.clone()), read_config(&cwd_config)?));
    }
    Ok((None, FileConfig::default()))
}

fn read_config(path: &Path) -> Result<FileConfig, String> {
    let text = fs::read_to_string(path)
        .map_err(|e| format!("failed to read config {}: {e}", path.display()))?;
    toml::from_str(&text).map_err(|e| format!("invalid config {}: {e}", path.display()))
}

pub fn resolve(args: &UploadArgs) -> Result<ResolvedConfig, String> {
    let (config_path, file) = load_optional_config(args.config.as_deref())?;

    let settings_path = first_path(
        args.settings.as_deref(),
        file.settings.as_deref(),
        Some(default_settings_path()),
    )
    .unwrap_or_else(default_settings_path);

    let settings = load_settings(&settings_path)?;

    let local_repository = first_path(
        args.local_repository.as_deref(),
        file.local_repository.as_deref(),
        settings.local_repository.clone(),
    )
    .unwrap_or_else(default_local_repository);

    let server_id = first_string(args.server_id.as_deref(), file.server_id.as_deref());
    let mut username = first_string(args.username.as_deref(), file.username.as_deref());
    let mut password = first_string(args.password.as_deref(), file.password.as_deref());

    if let Some(server_id) = server_id.as_deref() {
        if let Some(server) = settings.servers.get(server_id) {
            if username.is_none() {
                username = server.username.clone().filter(|v| !v.is_empty());
            }
            if password.is_none() {
                password = server.password.clone().filter(|v| !v.is_empty());
            }
        } else if settings_path.exists() {
            eprintln!("warning: settings.xml does not contain server id '{server_id}'");
        }
    }

    if let Some(warning) = warn_if_encrypted(password.as_deref()) {
        eprintln!("warning: {warning}");
    }

    Ok(ResolvedConfig {
        local_repository,
        repository_url: first_string(args.repository_url.as_deref(), file.repository_url.as_deref()),
        nexus_url: first_string(args.nexus_url.as_deref(), file.nexus_url.as_deref()),
        repository: first_string(args.repository.as_deref(), file.repository.as_deref()),
        nexus_version: first_string(args.nexus_version.as_deref(), file.nexus_version.as_deref())
            .unwrap_or_else(|| "3".to_string()),
        username,
        password,
        skip_existing: if args.no_skip_existing {
            false
        } else {
            file.skip_existing.unwrap_or(true)
        },
        dry_run: args.dry_run || file.dry_run.unwrap_or(false),
        skip_checksums: if args.no_skip_checksums {
            false
        } else {
            file.skip_checksums.unwrap_or(true)
        },
        skip_metadata: args.skip_metadata || file.skip_metadata.unwrap_or(false),
        fail_on_error: if args.no_fail_on_error {
            false
        } else {
            file.fail_on_error.unwrap_or(true)
        },
        includes: first_string(args.includes.as_deref(), file.includes.as_deref()),
        excludes: first_string(args.excludes.as_deref(), file.excludes.as_deref()),
        threads: args.threads.or(file.threads).unwrap_or(4).max(1),
        retries: args.retries.or(file.retries).unwrap_or(2),
        connect_timeout_ms: args
            .connect_timeout_ms
            .or(file.connect_timeout_ms)
            .unwrap_or(15_000),
        read_timeout_ms: args
            .read_timeout_ms
            .or(file.read_timeout_ms)
            .unwrap_or(120_000),
        settings_path,
        config_path,
    })
}

fn first_string(cli: Option<&str>, file: Option<&str>) -> Option<String> {
    trim_to_null(cli)
        .or_else(|| trim_to_null(file))
        .map(ToOwned::to_owned)
}

fn first_path(cli: Option<&Path>, file: Option<&str>, fallback: Option<PathBuf>) -> Option<PathBuf> {
    if let Some(path) = cli {
        return Some(path.to_path_buf());
    }
    if let Some(path) = trim_to_null(file) {
        return Some(PathBuf::from(path));
    }
    fallback
}

