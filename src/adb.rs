//! Calls the adb program from PATH.

use std::{net::SocketAddrV4, process::Command};

use anyhow::{Context, Result};

#[derive(Debug, PartialEq)]
pub struct Device {
    pub addr: SocketAddrV4,
    pub online: bool,
}

/// Devices that are connected by IP address. USB devices and emulators are not included.
pub fn devices() -> Result<Vec<Device>> {
    Ok(parse_devices(&run(&["devices"])?))
}

/// Returns true if adb is connected. adb can exit with 0 on failure, so read its output.
pub fn connect(addr: SocketAddrV4) -> Result<bool> {
    let text = run(&["connect", &addr.to_string()])?;
    Ok(text.starts_with("connected to") || text.starts_with("already connected to"))
}

pub fn disconnect(addr: SocketAddrV4) -> Result<()> {
    run(&["disconnect", &addr.to_string()]).map(drop)
}

pub fn pair(addr: SocketAddrV4, password: &str) -> Result<bool> {
    Ok(run(&["pair", &addr.to_string(), password])?.contains("Successfully paired"))
}

fn run(args: &[&str]) -> Result<String> {
    let out = Command::new("adb")
        .args(args)
        .output()
        .context("Cannot run adb. Is it in PATH?")?;
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn parse_devices(text: &str) -> Vec<Device> {
    text.lines()
        .filter_map(|line| {
            let (serial, state) = line.split_once('\t')?;
            Some(Device {
                addr: serial.parse().ok()?,
                online: state.trim() == "device",
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_only_ip_devices() {
        let text = "List of devices attached\r\n192.168.137.189:41415\tdevice\r\n\
                    192.168.137.189:44899\toffline\r\nemulator-5554\tdevice\r\n\r\n";
        let expected = [
            ("192.168.137.189:41415", true),
            ("192.168.137.189:44899", false),
        ]
        .map(|(a, online)| Device {
            addr: a.parse().unwrap(),
            online,
        });
        assert_eq!(parse_devices(text), expected);
    }
}
