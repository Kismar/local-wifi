//! The passphrase stays the same between runs, so the phone can remember the network.

use std::{fs, path::PathBuf};

use anyhow::{Context, Result};

const CHARS: &[u8; 32] = b"abcdefghijkmnpqrstuvwxyz23456789";

pub fn load_or_create() -> Result<String> {
    let dir = PathBuf::from(std::env::var_os("LOCALAPPDATA").context("LOCALAPPDATA is not set")?)
        .join("local-wifi");
    let path = dir.join("passphrase.txt");
    if path.exists() {
        return Ok(fs::read_to_string(path)?.trim().to_owned());
    }
    let pass = generate()?;
    fs::create_dir_all(dir)?;
    fs::write(path, &pass)?;
    Ok(pass)
}

pub fn generate() -> Result<String> {
    let mut bytes = [0u8; 12];
    getrandom::fill(&mut bytes).map_err(|e| anyhow::anyhow!("No random data: {e}"))?;
    // 32 characters divide 256 exactly, so each one has the same probability.
    Ok(bytes
        .iter()
        .map(|b| CHARS[*b as usize % 32] as char)
        .collect())
}
