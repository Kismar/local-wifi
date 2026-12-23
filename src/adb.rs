//! Calls the adb program from PATH.

use std::{net::SocketAddrV4, process::Command};

use anyhow::{Context, Result};

/// Returns true if adb is connected. adb can exit with 0 on failure, so read its output.
pub fn connect(addr: SocketAddrV4) -> Result<bool> {
    let out = Command::new("adb")
        .args(["connect", &addr.to_string()])
        .output()
        .context("Cannot run adb. Is it in PATH?")?;
    let text = String::from_utf8_lossy(&out.stdout);
    Ok(text.starts_with("connected to") || text.starts_with("already connected to"))
}
