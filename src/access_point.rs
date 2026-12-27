//! WPA2 access point through Wi-Fi Direct "legacy" mode. It does not share internet.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, mpsc::Sender},
    thread,
};

use windows::{
    Devices::WiFiDirect::{
        WiFiDirectAdvertisementPublisher, WiFiDirectAdvertisementPublisherStatus as Status,
        WiFiDirectConnectionListener, WiFiDirectConnectionRequest, WiFiDirectConnectionStatus,
        WiFiDirectDevice,
    },
    Foundation::TypedEventHandler,
    Security::Credentials::PasswordCredential,
    core::{HSTRING, Result},
};

pub enum Event {
    Started,
    Joined(String),
    Left(String),
    Failed(String),
    Stop,
}

/// Windows drops a client when its device object is released, so keep them here.
type Clients = Arc<Mutex<HashMap<HSTRING, WiFiDirectDevice>>>;

pub struct AccessPoint {
    publisher: WiFiDirectAdvertisementPublisher,
    _listener: WiFiDirectConnectionListener,
    clients: Clients,
}

impl AccessPoint {
    pub fn start(ssid: &str, passphrase: &str, events: Sender<Event>) -> Result<Self> {
        let clients = Clients::default();

        let listener = WiFiDirectConnectionListener::new()?;
        let (tx, held) = (events.clone(), clients.clone());
        listener.ConnectionRequested(&TypedEventHandler::new(
            move |_,
                  args: windows::core::Ref<
                windows::Devices::WiFiDirect::WiFiDirectConnectionRequestedEventArgs,
            >| {
                let request = args.ok()?.GetConnectionRequest()?;
                let (tx, held) = (tx.clone(), held.clone());
                // Accepting blocks, so do not do it on the event thread.
                thread::spawn(move || {
                    if let Err(e) = accept(&request, &tx, &held) {
                        eprintln!("Client error: {}", e.message());
                    }
                    let _ = request.Close();
                });
                Ok(())
            },
        ))?;

        let publisher = WiFiDirectAdvertisementPublisher::new()?;
        let advertisement = publisher.Advertisement()?;
        advertisement.SetIsAutonomousGroupOwnerEnabled(true)?;
        let legacy = advertisement.LegacySettings()?;
        legacy.SetIsEnabled(true)?;
        legacy.SetSsid(&HSTRING::from(ssid))?;
        let credential = PasswordCredential::new()?;
        credential.SetPassword(&HSTRING::from(passphrase))?;
        legacy.SetPassphrase(&credential)?;

        publisher.StatusChanged(&TypedEventHandler::new(
            move |_, args: windows::core::Ref<windows::Devices::WiFiDirect::WiFiDirectAdvertisementPublisherStatusChangedEventArgs>| {
                let args = args.ok()?;
                let _ = match args.Status()? {
                    Status::Started => events.send(Event::Started),
                    Status::Aborted => events.send(Event::Failed(format!("{:?}", args.Error()?))),
                    _ => Ok(()),
                };
                Ok(())
            },
        ))?;
        publisher.Start()?;

        Ok(Self {
            publisher,
            _listener: listener,
            clients,
        })
    }
}

impl Drop for AccessPoint {
    fn drop(&mut self) {
        let _ = self.publisher.Stop();
        // Take the devices out first: Close can call the status handler, which also locks.
        let devices = std::mem::take(&mut *self.clients.lock().unwrap());
        for device in devices.values() {
            let _ = device.Close();
        }
    }
}

fn accept(
    request: &WiFiDirectConnectionRequest,
    tx: &Sender<Event>,
    clients: &Clients,
) -> Result<()> {
    let id = request.DeviceInformation()?.Id()?;
    let device = WiFiDirectDevice::FromIdAsync(&id)?.join()?;

    let ips = device
        .GetConnectionEndpointPairs()?
        .into_iter()
        .map(|pair| Ok(pair.RemoteHostName()?.ToString()?.to_string_lossy()))
        .collect::<Result<Vec<_>>>()?;

    let (events, held, key, left) = (tx.clone(), clients.clone(), id.clone(), ips.clone());
    device.ConnectionStatusChanged(&TypedEventHandler::new(
        move |device: windows::core::Ref<WiFiDirectDevice>, _| {
            if device.ok()?.ConnectionStatus()? == WiFiDirectConnectionStatus::Disconnected {
                held.lock().unwrap().remove(&key);
                for ip in &left {
                    let _ = events.send(Event::Left(ip.clone()));
                }
            }
            Ok(())
        },
    ))?;

    for ip in ips {
        let _ = tx.send(Event::Joined(ip));
    }
    clients.lock().unwrap().insert(id, device);
    Ok(())
}
