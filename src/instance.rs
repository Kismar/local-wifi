//! Lets only one `up` operate at a time. Other commands can find it and stop it.
//!
//! The `up` process holds a named Windows event. Windows removes the event when the process
//! ends, also after a crash, so the event always shows the correct condition.

use std::{
    fs,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail};
use windows::{
    Win32::{
        Foundation::{ERROR_ALREADY_EXISTS, ERROR_FILE_NOT_FOUND, GetLastError, HANDLE},
        System::{
            Console::{CTRL_BREAK_EVENT, CTRL_C_EVENT, SetConsoleCtrlHandler},
            Threading::{
                CreateEventW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, SetEvent,
                WaitForSingleObject,
            },
        },
    },
    core::{BOOL, PCWSTR, w},
};

use crate::passphrase;

// The tests use different names, because a real network can be on.
const EVENT: PCWSTR = if cfg!(test) {
    w!("Local\\local-wifi-test-stop")
} else {
    w!("Local\\local-wifi-stop")
};
const FILE: &str = if cfg!(test) {
    "network-test.txt"
} else {
    "network.txt"
};
const POLL: Duration = Duration::from_millis(200);

/// This process has the instance, so its console events must stop the network.
static ACTIVE: AtomicBool = AtomicBool::new(false);

/// The one `up` that operates. Other processes can start one when this value is dropped.
pub struct Instance(Arc<OwnedHandle>);

impl Instance {
    /// Returns None if a different `up` operates.
    pub fn claim() -> Result<Option<Self>> {
        let event = unsafe {
            let event = CreateEventW(None, true, false, EVENT)?;
            let exists = GetLastError() == ERROR_ALREADY_EXISTS;
            let event = OwnedHandle::from_raw_handle(event.0);
            if exists {
                return Ok(None);
            }
            event
        };
        // A process that was killed can leave an old file.
        let _ = fs::remove_file(file()?);
        Ok(Some(Self(Arc::new(event))))
    }

    /// Calls `stop` after Ctrl+C, after `local-wifi stop`, or when the user closes the window.
    pub fn on_stop(&self, stop: impl FnOnce() + Send + 'static) -> Result<()> {
        let event = self.0.clone();
        thread::spawn(move || {
            unsafe { WaitForSingleObject(handle(&event), INFINITE) };
            stop();
        });
        ACTIVE.store(true, Ordering::SeqCst);
        unsafe { SetConsoleCtrlHandler(Some(on_console_event), true)? };
        Ok(())
    }

    /// Tells the other commands that the network is on.
    pub fn publish(&self, ssid: &str, passphrase: &str) -> Result<()> {
        fs::create_dir_all(passphrase::dir()?)?;
        fs::write(file()?, format!("{ssid}\n{passphrase}"))?;
        Ok(())
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        ACTIVE.store(false, Ordering::SeqCst);
        if let Ok(file) = file() {
            let _ = fs::remove_file(file);
        }
        // The thread in `on_stop` also holds the event, so let it end.
        let _ = unsafe { SetEvent(handle(&self.0)) };
    }
}

pub fn is_running() -> Result<bool> {
    Ok(open()?.is_some())
}

/// The name and the passphrase of the network that is on. Waits if it only starts now.
pub fn network(timeout: Duration) -> Result<(String, String)> {
    let end = Instant::now() + timeout;
    loop {
        if is_running()?
            && let Ok(text) = fs::read_to_string(file()?)
            && let Some((ssid, passphrase)) = text.split_once('\n')
        {
            return Ok((ssid.to_owned(), passphrase.to_owned()));
        }
        if Instant::now() >= end {
            bail!("The network did not start");
        }
        thread::sleep(POLL);
    }
}

/// Stops the network and waits for the end of its process. Returns false if it was not on.
pub fn stop(timeout: Duration) -> Result<bool> {
    if !signal()? {
        return Ok(false);
    }
    let end = Instant::now() + timeout;
    while is_running()? {
        if Instant::now() >= end {
            bail!("The network did not stop");
        }
        thread::sleep(POLL);
    }
    Ok(true)
}

fn signal() -> Result<bool> {
    let Some(event) = open()? else {
        return Ok(false);
    };
    unsafe { SetEvent(handle(&event))? };
    Ok(true)
}

fn open() -> Result<Option<OwnedHandle>> {
    match unsafe { OpenEventW(EVENT_MODIFY_STATE, false, EVENT) } {
        Ok(event) => Ok(Some(unsafe { OwnedHandle::from_raw_handle(event.0) })),
        Err(e) if e.code() == ERROR_FILE_NOT_FOUND.to_hresult() => Ok(None),
        Err(e) => Err(e).context("Cannot examine the network process"),
    }
}

unsafe extern "system" fn on_console_event(kind: u32) -> BOOL {
    // Without an instance, the event belongs to a different process.
    if !ACTIVE.load(Ordering::SeqCst) {
        return false.into();
    }
    let _ = signal();
    // Windows kills the process when this function returns, but not after Ctrl+C.
    // Give the network time to stop. The process usually ends before this time.
    if kind != CTRL_C_EVENT && kind != CTRL_BREAK_EVENT {
        thread::sleep(Duration::from_secs(30));
    }
    true.into()
}

fn handle(event: &OwnedHandle) -> HANDLE {
    HANDLE(event.as_raw_handle())
}

fn file() -> Result<PathBuf> {
    Ok(passphrase::dir()?.join(FILE))
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    #[test]
    fn allows_one_instance_and_stops_it() {
        let time = Duration::from_secs(5);
        assert!(!stop(time).unwrap());

        let instance = Instance::claim().unwrap().unwrap();
        assert!(Instance::claim().unwrap().is_none());
        assert!(network(Duration::ZERO).is_err());
        instance.publish("name", "secret").unwrap();
        assert_eq!(
            network(Duration::ZERO).unwrap(),
            ("name".into(), "secret".into())
        );

        let (tx, rx) = mpsc::channel();
        instance.on_stop(move || tx.send(()).unwrap()).unwrap();
        let up = thread::spawn(move || {
            rx.recv().unwrap();
            drop(instance);
        });
        assert!(stop(time).unwrap());
        up.join().unwrap();
        assert!(!is_running().unwrap());
    }
}
