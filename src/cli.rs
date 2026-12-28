use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(
    name = "nexus-repo-uploader",
    version,
    about = "Upload a local offline Maven repository to Nexus or any Maven-compatible repository."
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Command>,

    #[command(flatten)]
    pub upload: UploadArgs,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Generate a sample config file in the current directory.
    Init {
        /// Overwrite an existing sample config file.
        #[arg(long)]
        force: bool,
    },
    /// Upload a local Maven repository.
    Upload(UploadArgs),
}

#[derive(Debug, Clone, Default, Parser)]
pub struct UploadArgs {
    /// Optional config file. Defaults to ./nexus-repo-uploader.toml when present.
    #[arg(long)]
    pub config: Option<PathBuf>,

    /// Maven settings.xml. Defaults to ~/.m2/settings.xml.
    #[arg(long)]
    pub settings: Option<PathBuf>,

    /// Local Maven repository directory.
    #[arg(long)]
    pub local_repository: Option<PathBuf>,

    /// Full target repository URL.
    #[arg(long)]
    pub repository_url: Option<String>,

    /// Nexus base URL, for example http://localhost:8081.
    #[arg(long)]
    pub nexus_url: Option<String>,

    /// Target repository id, for example maven-releases.
    #[arg(long)]
    pub repository: Option<String>,

    /// Nexus major version: 3 or 2.
    #[arg(long)]
    pub nexus_version: Option<String>,

    /// Server id in Maven settings.xml.
    #[arg(long)]
    pub server_id: Option<String>,

    /// HTTP Basic username.
    #[arg(long)]
    pub username: Option<String>,

    /// HTTP Basic password.
    #[arg(long)]
    pub password: Option<String>,

    /// Upload files even if they already exist remotely.
    #[arg(long)]
    pub no_skip_existing: bool,

    /// List files without uploading.
    #[arg(long)]
    pub dry_run: bool,

    /// Upload checksum files as well.
    #[arg(long)]
    pub no_skip_checksums: bool,

    /// Skip maven-metadata*.xml files.
    #[arg(long)]
    pub skip_metadata: bool,

    /// Continue even if some files fail.
    #[arg(long)]
    pub no_fail_on_error: bool,

    /// Comma-separated path prefixes or globs to include.
    #[arg(long)]
    pub includes: Option<String>,

    /// Comma-separated path prefixes or globs to exclude.
    #[arg(long)]
    pub excludes: Option<String>,

    /// Concurrent upload threads.
    #[arg(long)]
    pub threads: Option<usize>,

    /// Retry count for retryable failures.
    #[arg(long)]
    pub retries: Option<u32>,

    /// HTTP connect timeout in milliseconds.
    #[arg(long)]
    pub connect_timeout_ms: Option<u64>,

    /// HTTP read timeout in milliseconds.
    #[arg(long)]
    pub read_timeout_ms: Option<u64>,
}
