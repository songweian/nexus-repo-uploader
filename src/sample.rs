pub const SAMPLE_CONFIG_FILE: &str = "nexus-repo-uploader.toml";

pub const SAMPLE_CONFIG: &str = r#"# Sample configuration for nexus-repo-uploader.
# All fields are optional. Command-line flags override this file.
# If this file is absent, the tool reads Maven settings from ~/.m2/settings.xml
# (or %USERPROFILE%\.m2\settings.xml on Windows).

# Path to Maven settings.xml. Leave empty to use the default Maven location.
settings = ""

# Local offline Maven repository. Leave empty to use settings.xml or ~/.m2/repository.
local_repository = ""

# Full target repository URL. When set, nexus_url / repository / nexus_version are ignored.
repository_url = "http://localhost:8081/repository/maven-releases"

# Nexus base URL and repository id, used when repository_url is empty.
nexus_url = "http://localhost:8081"
repository = "maven-releases"
# 3 => /repository/<id>, 2 => /content/repositories/<id>
nexus_version = "3"

# Server id in Maven settings.xml used to resolve username/password.
server_id = "nexus"
# Optional explicit credentials. Prefer settings.xml or environment variables.
username = ""
password = ""

skip_existing = true
dry_run = false
skip_checksums = true
skip_metadata = false
fail_on_error = true

# Comma-separated path prefixes or globs, relative to the local repository root.
includes = ""
excludes = ""

threads = 4
retries = 2
connect_timeout_ms = 15000
read_timeout_ms = 120000
"#;
