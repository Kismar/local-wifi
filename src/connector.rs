//! Keeps adb connected to each phone on the local network.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fmt::Display,
    net::{Ipv4Addr, SocketAddrV4},
    time::Duration,
};

use anyhow::Result;

use crate::{adb, disconnected, discovery, passphrase, qr};

/// One failure can be a temporary problem, so do not ask to pair immediately.
const FAILURES_BEFORE_PAIRING: u32 = 3;
const SEARCH: Duration = Duration::from_secs(1);

/// The address with the name of the phone, if the tool knows it.
pub fn with_name(ip: Ipv4Addr, address: impl Display) -> String {
    match adb::name(ip) {
        Some(name) => format!("{address} ({name})"),
        None => address.to_string(),
    }
}

/// Finds out if the user means this phone. The text is a name, an IP address or IP:PORT.
/// The port is not important, because it changes each time Wireless debugging starts.
pub fn is_phone(text: &str, ip: Ipv4Addr, name: &str) -> bool {
    let address = text.split_once(':').map_or(text, |(ip, _)| ip);
    address.parse() == Ok(ip) || (!name.is_empty() && text.to_lowercase() == name.to_lowercase())
}

struct Pairing {
    name: String,
    password: String,
}

#[derive(Default)]
pub struct Connector {
    pub connected: BTreeMap<Ipv4Addr, SocketAddrV4>,
    failures: HashMap<Ipv4Addr, u32>,
    pairing: Option<Pairing>,
}

impl Connector {
    /// Does one check: removes dead entries and connects new phones.
    /// Phones that the user disconnected stay disconnected.
    pub fn step(&mut self) -> Result<()> {
        let mut online = BTreeMap::new();
        let disconnected = disconnected::load()?;
        for device in adb::devices()? {
            if !discovery::is_local(*device.addr.ip()) {
                continue;
            }
            if device.online && !disconnected.contains_key(device.addr.ip()) {
                online.insert(*device.addr.ip(), device.addr);
            } else {
                adb::disconnect(device.addr)?;
            }
        }
        for (ip, addr) in &self.connected {
            if !online.contains_key(ip) {
                println!("adb disconnected: {}", with_name(*ip, addr));
            }
        }

        let mut failed = BTreeSet::new();
        let services = discovery::find(discovery::CONNECT, SEARCH)?;
        // The user can disconnect a phone during the search, so read the list again.
        let disconnected = disconnected::load()?;
        for service in services {
            let ip = *service.addr.ip();
            if disconnected.contains_key(&ip) {
                continue;
            }
            // A closed port does not mean that the phone is not paired, so do not count it.
            if online.contains_key(&ip) || !discovery::is_open(service.addr) {
                continue;
            }
            if adb::connect(service.addr)? {
                online.insert(ip, service.addr);
            } else {
                failed.insert(ip);
            }
        }
        failed.retain(|ip| !online.contains_key(ip));
        self.failures.retain(|ip, _| failed.contains(ip));
        for ip in failed {
            *self.failures.entry(ip).or_default() += 1;
        }
        for (ip, addr) in &online {
            if self.connected.get(ip) != Some(addr) {
                // The name is only for the messages, so continue without it after an error.
                let _ = adb::read_name(*addr);
                println!("adb connected: {}", with_name(*ip, addr));
            }
        }
        self.connected = online;
        Ok(())
    }

    /// Shows a QR code and pairs, if a phone does not accept the connection again and again.
    pub fn pair_if_necessary(&mut self) -> Result<()> {
        if self
            .failures
            .values()
            .any(|n| *n >= FAILURES_BEFORE_PAIRING)
        {
            self.pair()?;
        } else {
            self.pairing = None;
        }
        Ok(())
    }

    /// The phone reads a name and a password from the QR code, then announces that name.
    fn pair(&mut self) -> Result<()> {
        if self.pairing.is_none() {
            let pairing = Pairing {
                name: format!("local-wifi-{}", passphrase::generate()?),
                password: passphrase::generate()?,
            };
            println!(
                "{}",
                qr::render(&qr::adb_pairing(&pairing.name, &pairing.password))?
            );
            println!("The phone is not paired. On the phone, open");
            println!("Wireless debugging > Pair device with QR code, and scan this code.");
            self.pairing = Some(pairing);
        }
        let Some(pairing) = &self.pairing else {
            return Ok(());
        };
        for service in discovery::find(discovery::PAIRING, SEARCH)? {
            if service.instance == pairing.name {
                if adb::pair(service.addr, &pairing.password)? {
                    println!("Phone paired");
                    self.failures.clear();
                } else {
                    println!("Pairing failed. Scan the new code.");
                }
                self.pairing = None;
                break;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_a_phone_by_name_or_address() {
        let ip = Ipv4Addr::new(192, 168, 137, 20);
        for text in ["my PHONE", "192.168.137.20", "192.168.137.20:40001"] {
            assert!(is_phone(text, ip, "My phone"), "{text}");
        }
        for text in ["", "phone", "192.168.137.2", "192.168.137.21:40001"] {
            assert!(!is_phone(text, ip, "My phone"), "{text}");
        }
        assert!(!is_phone("", ip, ""));
    }
}
