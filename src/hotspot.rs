//! Windows Mobile Hotspot. It shares the laptop's internet with the phone.

use std::{
    collections::BTreeMap,
    net::Ipv4Addr,
    sync::mpsc::{self, RecvTimeoutError, Sender},
    thread::{self, JoinHandle},
    time::Duration,
};

use anyhow::{Context, Result, bail};
use windows::{
    Networking::{
        Connectivity::NetworkInformation,
        NetworkOperators::{
            NetworkOperatorTetheringManager as Manager,
            NetworkOperatorTetheringSessionAccessPointConfiguration as SessionConfig,
            TetheringOperationStatus, TetheringOperationalState as State,
        },
    },
    core::HSTRING,
};

use crate::access_point::Event;

const CHECK: Duration = Duration::from_secs(2);

/// The hotspot stops when this value is dropped.
pub struct Hotspot {
    stop: Option<Sender<()>>,
    worker: Option<JoinHandle<()>>,
}

impl Hotspot {
    pub fn start(ssid: &str, passphrase: &str, events: Sender<Event>) -> Result<Self> {
        let (ssid, passphrase) = (HSTRING::from(ssid), HSTRING::from(passphrase));
        let (stop, stopped) = mpsc::channel::<()>();
        let (ready, started) = mpsc::channel();
        // The Windows objects cannot move between threads, so the worker makes and uses them.
        let worker = thread::spawn(move || {
            let (manager, config) = match open(&ssid, &passphrase) {
                Ok(open) => open,
                Err(e) => {
                    let _ = ready.send(Err(e));
                    return;
                }
            };
            let _ = ready.send(Ok(()));
            let _ = events.send(Event::Started);

            let mut clients = BTreeMap::new();
            while stopped.recv_timeout(CHECK) == Err(RecvTimeoutError::Timeout) {
                if let Err(e) = check(&manager, &config, &mut clients, &events) {
                    let _ = events.send(Event::Failed(format!("{e:#}")));
                    break;
                }
            }
            if let Err(e) = manager.StopTetheringAsync().and_then(|op| op.join()) {
                eprintln!("Cannot stop the hotspot: {}", e.message());
            }
        });
        started.recv().context("The hotspot thread stopped")??;
        Ok(Self {
            stop: Some(stop),
            worker: Some(worker),
        })
    }
}

/// Starts the hotspot.
fn open(ssid: &HSTRING, passphrase: &HSTRING) -> Result<(Manager, SessionConfig)> {
    let profile = NetworkInformation::GetInternetConnectionProfile()
        .context("The laptop has no internet connection to share")?;
    let manager = Manager::CreateFromConnectionProfile(&profile)
        .context("Windows cannot share this internet connection")?;
    if manager.TetheringOperationalState()? != State::Off {
        bail!("Windows Mobile Hotspot is already on. Set it to off first.");
    }
    // A session configuration does not change the hotspot settings that the user saved.
    let config = SessionConfig::new()?;
    config.SetSsid(ssid)?;
    config.SetPassphrase(passphrase)?;
    turn_on(&manager, &config)?;
    Ok((manager, config))
}

impl Drop for Hotspot {
    fn drop(&mut self) {
        self.stop.take(); // closes the channel, which stops the worker
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn turn_on(manager: &Manager, config: &SessionConfig) -> Result<()> {
    let result = manager
        .StartTetheringAsync2(config)
        .context("This Windows version cannot start a hotspot for one session")?
        .join()?;
    let status = result.Status()?;
    if status != TetheringOperationStatus::Success {
        let detail = result.AdditionalErrorMessage()?.to_string_lossy();
        bail!("Windows cannot start the hotspot: {status:?} {detail}");
    }
    Ok(())
}

/// Reports phones that join or leave. Windows stops a hotspot without clients, so start it again.
fn check(
    manager: &Manager,
    config: &SessionConfig,
    clients: &mut BTreeMap<String, String>,
    events: &Sender<Event>,
) -> Result<()> {
    if manager.TetheringOperationalState()? == State::Off {
        turn_on(manager, config)?;
    }
    let mut now = BTreeMap::new();
    for client in manager.GetTetheringClients()? {
        let mac = client.MacAddress()?.to_string_lossy();
        let ip = client
            .HostNames()?
            .into_iter()
            .filter_map(|h| Some(h.ToString().ok()?.to_string_lossy()))
            .find(|h| h.parse::<Ipv4Addr>().is_ok());
        now.insert(mac.clone(), ip.unwrap_or(mac));
    }
    for (mac, ip) in &now {
        if !clients.contains_key(mac) {
            let _ = events.send(Event::Joined(ip.clone()));
        }
    }
    for (mac, ip) in clients.iter() {
        if !now.contains_key(mac) {
            let _ = events.send(Event::Left(ip.clone()));
        }
    }
    *clients = now;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Uses the real Wi-Fi adapter: cargo test -- --ignored --nocapture
    #[test]
    #[ignore]
    fn starts_and_stops() {
        let pass = crate::passphrase::load_or_create().unwrap();
        let (tx, rx) = mpsc::channel();
        let hotspot = Hotspot::start("local-wifi-debug", &pass, tx).unwrap();
        println!("hotspot on");
        thread::sleep(Duration::from_secs(60));
        drop(hotspot);
        for event in rx {
            match event {
                Event::Started => println!("started"),
                Event::Joined(ip) => println!("joined {ip}"),
                Event::Left(ip) => println!("left {ip}"),
                Event::Failed(why) => panic!("{why}"),
                Event::Stop => {}
            }
        }
        let profile = NetworkInformation::GetInternetConnectionProfile().unwrap();
        let manager = Manager::CreateFromConnectionProfile(&profile).unwrap();
        assert_eq!(manager.TetheringOperationalState().unwrap(), State::Off);
    }
}
