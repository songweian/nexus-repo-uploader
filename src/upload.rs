use crate::config::ResolvedConfig;
use crate::filter::{is_checksum, is_metadata, ArtifactFileFilter};
use crate::http::HttpClient;
use crate::paths::{artifact_url, resolve_base_url};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use walkdir::WalkDir;

#[derive(Debug, Default)]
pub struct UploadStats {
    pub uploaded: usize,
    pub skipped: usize,
    pub failed: usize,
    pub planned: usize,
}

pub fn upload(config: &ResolvedConfig) -> Result<UploadStats, String> {
    let base_url = resolve_base_url(
        config.repository_url.as_deref(),
        config.nexus_url.as_deref(),
        config.repository.as_deref(),
        Some(config.nexus_version.as_str()),
    )?;

    if !config.local_repository.is_dir() {
        return Err(format!(
            "local repository does not exist or is not a directory: {}",
            config.local_repository.display()
        ));
    }

    let files = scan(&config.local_repository, config)?;
    println!("Settings file    : {}", config.settings_path.display());
    if let Some(path) = &config.config_path {
        println!("Config file      : {}", path.display());
    } else {
        println!("Config file      : <none>");
    }
    println!("Local repository : {}", config.local_repository.display());
    println!("Target repository: {base_url}");
    println!("Files to process : {}", files.len());
    if config.dry_run {
        println!("Dry run enabled; no files will be uploaded");
    }

    let client = HttpClient::new(
        config.username.as_deref(),
        config.password.as_deref(),
        config.connect_timeout_ms,
        config.read_timeout_ms,
    );

    let stats = if config.threads <= 1 || files.len() <= 1 {
        let mut stats = UploadStats::default();
        for file in &files {
            process_one(&client, config, &base_url, file, &mut stats);
        }
        stats
    } else {
        upload_parallel(&client, config, &base_url, files)?
    };

    println!(
        "Upload finished. uploaded={}, skipped={}, failed={}, planned={}",
        stats.uploaded, stats.skipped, stats.failed, stats.planned
    );
    if config.fail_on_error && stats.failed > 0 {
        return Err(format!("failed to upload {} file(s)", stats.failed));
    }
    Ok(stats)
}

fn scan(root: &Path, config: &ResolvedConfig) -> Result<Vec<PathBuf>, String> {
    let filter = ArtifactFileFilter::new(
        config.skip_checksums,
        config.skip_metadata,
        config.includes.as_deref(),
        config.excludes.as_deref(),
    );
    let mut files = Vec::new();
    for entry in WalkDir::new(root).into_iter().filter_map(|e| e.ok()) {
        if !entry.file_type().is_file() {
            continue;
        }
        let relative = relativize(root, entry.path());
        if filter.accept(&relative) {
            files.push(entry.path().to_path_buf());
        }
    }
    files.sort_by_key(|path| rank(path));
    Ok(files)
}

fn rank(path: &Path) -> u8 {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    if is_metadata(name) {
        2
    } else if is_checksum(name) {
        3
    } else {
        1
    }
}

fn relativize(root: &Path, file: &Path) -> String {
    file.strip_prefix(root)
        .unwrap_or(file)
        .to_string_lossy()
        .replace('\\', "/")
}

fn upload_parallel(
    client: &HttpClient,
    config: &ResolvedConfig,
    base_url: &str,
    files: Vec<PathBuf>,
) -> Result<UploadStats, String> {
    let queue = Arc::new(Mutex::new(files));
    let uploaded = Arc::new(AtomicUsize::new(0));
    let skipped = Arc::new(AtomicUsize::new(0));
    let failed = Arc::new(AtomicUsize::new(0));
    let planned = Arc::new(AtomicUsize::new(0));
    let mut handles = Vec::new();

    for _ in 0..config.threads {
        let queue = Arc::clone(&queue);
        let uploaded = Arc::clone(&uploaded);
        let skipped = Arc::clone(&skipped);
        let failed = Arc::clone(&failed);
        let planned = Arc::clone(&planned);
        let client = client.clone();
        let config = config.clone();
        let base_url = base_url.to_string();
        handles.push(thread::spawn(move || loop {
            let next = {
                let mut guard = queue.lock().expect("queue lock");
                guard.pop()
            };
            let Some(file) = next else {
                break;
            };
            let mut local = UploadStats::default();
            process_one(&client, &config, &base_url, &file, &mut local);
            uploaded.fetch_add(local.uploaded, Ordering::Relaxed);
            skipped.fetch_add(local.skipped, Ordering::Relaxed);
            failed.fetch_add(local.failed, Ordering::Relaxed);
            planned.fetch_add(local.planned, Ordering::Relaxed);
        }));
    }

    for handle in handles {
        handle
            .join()
            .map_err(|_| "upload worker panicked".to_string())?;
    }

    Ok(UploadStats {
        uploaded: uploaded.load(Ordering::Relaxed),
        skipped: skipped.load(Ordering::Relaxed),
        failed: failed.load(Ordering::Relaxed),
        planned: planned.load(Ordering::Relaxed),
    })
}

fn process_one(
    client: &HttpClient,
    config: &ResolvedConfig,
    base_url: &str,
    file: &Path,
    stats: &mut UploadStats,
) {
    let relative = relativize(&config.local_repository, file);
    let url = artifact_url(base_url, &relative);
    match process_one_inner(client, config, &url, file, &relative) {
        Ok(Outcome::Uploaded) => {
            stats.uploaded += 1;
            println!("Uploaded {relative}");
        }
        Ok(Outcome::Skipped) => {
            stats.skipped += 1;
        }
        Ok(Outcome::Planned) => {
            stats.planned += 1;
            println!("[dry-run] PUT {relative}");
        }
        Err(err) => {
            stats.failed += 1;
            eprintln!("Failed {relative}: {err}");
        }
    }
}

enum Outcome {
    Uploaded,
    Skipped,
    Planned,
}

fn process_one_inner(
    client: &HttpClient,
    config: &ResolvedConfig,
    url: &str,
    file: &Path,
    relative: &str,
) -> Result<Outcome, String> {
    if config.skip_existing && !config.dry_run && client.exists(url)? {
        return Ok(Outcome::Skipped);
    }
    if config.dry_run {
        return Ok(Outcome::Planned);
    }
    put_with_retry(client, config, url, file, relative)
}

fn put_with_retry(
    client: &HttpClient,
    config: &ResolvedConfig,
    url: &str,
    file: &Path,
    relative: &str,
) -> Result<Outcome, String> {
    let attempts = config.retries + 1;
    let mut last = String::new();
    for attempt in 1..=attempts {
        match client.put_file(url, file) {
            Ok(response) if response.success() => return Ok(Outcome::Uploaded),
            Ok(response) if config.skip_existing && response.already_exists() => {
                println!("Skip existing {relative} (HTTP {})", response.status);
                return Ok(Outcome::Skipped);
            }
            Ok(response) => {
                last = format!(
                    "HTTP {}{}",
                    response.status,
                    if response.body.is_empty() {
                        String::new()
                    } else {
                        format!(" {}", response.body)
                    }
                );
                if !is_retryable(response.status) || attempt == attempts {
                    break;
                }
            }
            Err(err) => {
                last = err;
                if attempt == attempts {
                    break;
                }
            }
        }
        eprintln!("Retry {attempt}/{} for {relative}: {last}", config.retries);
        thread::sleep(Duration::from_millis((200 * attempt as u64).min(2000)));
    }
    Err(last)
}

fn is_retryable(status: u16) -> bool {
    status == 408 || status == 429 || status >= 500
}
