mod cli;
mod config;
mod filter;
mod http;
mod paths;
mod sample;
mod settings;
mod upload;

use clap::Parser;
use cli::{Cli, Command};
use sample::{SAMPLE_CONFIG, SAMPLE_CONFIG_FILE};
use std::fs;
use std::path::Path;
use std::process;

fn main() {
    if let Err(err) = run() {
        eprintln!("error: {err}");
        process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let cli = Cli::parse();
    match cli.command {
        Some(Command::Init { force }) => init_config(force),
        Some(Command::Upload(args)) => {
            let resolved = config::resolve(&args)?;
            upload::upload(&resolved).map(|_| ())
        }
        None => {
            let resolved = config::resolve(&cli.upload)?;
            upload::upload(&resolved).map(|_| ())
        }
    }
}

fn init_config(force: bool) -> Result<(), String> {
    let path = Path::new(SAMPLE_CONFIG_FILE);
    if path.exists() && !force {
        return Err(format!(
            "{} already exists; re-run with --force to overwrite",
            path.display()
        ));
    }
    fs::write(path, SAMPLE_CONFIG)
        .map_err(|e| format!("failed to write {}: {e}", path.display()))?;
    println!("Wrote sample config to {}", path.display());
    Ok(())
}
