//! Calls the adb program.

use std::{env, net::SocketAddrV4, path::PathBuf, process::Command, sync::LazyLock};

use anyhow::{Context, Result};

/// adb from PATH, or from the Android SDK, because Android Studio does not change PATH.
static ADB: LazyLock<PathBuf> = LazyLock::new(|| {
    let path = env::var_os("PATH").unwrap_or_default();
    let in_path = env::split_paths(&path).map(|dir| dir.join("adb.exe"));
    let sdks = [
        env::var_os("ANDROID_HOME").map(PathBuf::from),
        env::var_os("LOCALAPPDATA").map(|dir| PathBuf::from(dir).join(r"Android\Sdk")),
    ];
    let in_sdk = sdks
        .into_iter()
        .flatten()
        .map(|sdk| sdk.join(r"platform-tools\adb.exe"));
    in_path
        .chain(in_sdk)
        .find(|file| file.is_file())
        .unwrap_or_else(|| "adb".into())
});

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
    let out = Command::new(&*ADB)
        .args(args)
        .output()
        .context("Cannot run adb. Install it: winget install Google.PlatformTools")?;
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
        let text = "List of devices attached\r\n192.168.137.20:40001\tdevice\r\n\
                    192.168.137.20:40002\toffline\r\nemulator-5554\tdevice\r\n\r\n";
        let expected = [
            ("192.168.137.20:40001", true),
            ("192.168.137.20:40002", false),
        ]
        .map(|(a, online)| Device {
            addr: a.parse().unwrap(),
            online,
        });
        assert_eq!(parse_devices(text), expected);
    }
}
