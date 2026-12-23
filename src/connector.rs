//! Keeps adb connected to each phone on the local network.

use std::{
    collections::{BTreeSet, HashMap},
    net::Ipv4Addr,
    time::Duration,
};

use anyhow::Result;

use crate::{adb, discovery, passphrase, qr};

/// One failure can be a temporary problem, so do not ask to pair immediately.
const FAILURES_BEFORE_PAIRING: u32 = 3;
const SEARCH: Duration = Duration::from_secs(1);

struct Pairing {
    name: String,
    password: String,
}

#[derive(Default)]
pub struct Connector {
    pub connected: BTreeSet<Ipv4Addr>,
    failures: HashMap<Ipv4Addr, u32>,
    pairing: Option<Pairing>,
}

impl Connector {
    /// Does one check: removes dead entries, connects new phones, and pairs if necessary.
    pub fn step(&mut self) -> Result<()> {
        let mut online = BTreeSet::new();
        for device in adb::devices()? {
            if !discovery::is_local(*device.addr.ip()) {
                continue;
            }
            if device.online {
                online.insert(*device.addr.ip());
            } else {
                adb::disconnect(device.addr)?;
            }
        }
        for ip in self.connected.difference(&online) {
            println!("adb disconnected: {ip}");
        }

        let mut failed = BTreeSet::new();
        for service in discovery::find(discovery::CONNECT, SEARCH)? {
            let ip = *service.addr.ip();
            // A closed port does not mean that the phone is not paired, so do not count it.
            if online.contains(&ip) || !discovery::is_open(service.addr) {
                continue;
            }
            if adb::connect(service.addr)? {
                println!("adb connected: {}", service.addr);
                online.insert(ip);
            } else {
                failed.insert(ip);
            }
        }
        self.failures
            .retain(|ip, _| failed.contains(ip) && !online.contains(ip));
        for ip in failed.difference(&online) {
            *self.failures.entry(*ip).or_default() += 1;
        }
        self.connected = online;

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
