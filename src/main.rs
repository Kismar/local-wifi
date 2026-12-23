mod access_point;
mod adb;
mod connector;
mod discovery;
mod hotspot;
mod passphrase;
mod qr;

use std::{sync::mpsc, thread, time::Duration};

use anyhow::{Result, bail};
use clap::{Parser, Subcommand};

/// Local-only Wi-Fi network for wireless Android debugging.
#[derive(Parser)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Start the network, show its QR code, and keep adb connected. Ctrl+C stops it.
    Up {
        #[arg(long, default_value = "local-wifi-debug")]
        ssid: String,
        /// Share the laptop's internet with the phone (uses Windows Mobile Hotspot).
        #[arg(long)]
        internet: bool,
    },
    /// Show the adb ports that phones announce on the network.
    Find,
    /// Find a paired phone and connect adb to it.
    Connect,
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Up { ssid, internet } => up(&ssid, internet),
        Command::Find => {
            for s in find()? {
                println!("{}  {}", s.addr, s.instance);
            }
            Ok(())
        }
        Command::Connect => connect(),
    }
}

fn connect() -> Result<()> {
    let mut connector = connector::Connector::default();
    for _ in 0..3 {
        connector.step()?;
        if !connector.connected.is_empty() {
            for ip in &connector.connected {
                println!("Ready: {ip}");
            }
            return Ok(());
        }
    }
    bail!("Cannot connect. Is Wireless debugging on? To pair a phone, use the up command.")
}

/// Runs until the program stops. Tries again after an error.
fn keep_connected() {
    if let Err(e) = discovery::wait_until_ready(Duration::from_secs(20)) {
        eprintln!("Cannot use the network: {e:#}");
    }
    let mut connector = connector::Connector::default();
    let mut last_error = String::new();
    loop {
        let error = connector
            .step()
            .err()
            .map(|e| format!("{e:#}"))
            .unwrap_or_default();
        if !error.is_empty() && error != last_error {
            eprintln!("Connection check failed: {error}");
        }
        last_error = error;
        thread::sleep(Duration::from_secs(1));
    }
}

fn find() -> Result<Vec<discovery::Service>> {
    let found = discovery::find(discovery::CONNECT, Duration::from_secs(3))?;
    if found.is_empty() {
        bail!("No phone found. Set Wireless debugging to on.");
    }
    Ok(found)
}

fn up(ssid: &str, internet: bool) -> Result<()> {
    let pass = passphrase::load_or_create()?;
    let (tx, rx) = mpsc::channel();
    let stop = tx.clone();
    ctrlc::set_handler(move || {
        let _ = stop.send(access_point::Event::Stop);
    })?;

    // Only one of them can operate at a time. Each one stops when it goes out of scope.
    let _hotspot;
    let _access_point;
    if internet {
        _hotspot = hotspot::Hotspot::start(ssid, &pass, tx)?;
    } else {
        _access_point = access_point::AccessPoint::start(ssid, &pass, tx)?;
    }
    println!("{}", qr::render(&qr::wifi(ssid, &pass))?);
    println!("SSID: {ssid}\nPassphrase: {pass}\nPress Ctrl+C to stop.");

    for event in rx {
        match event {
            access_point::Event::Started => {
                println!("Network started");
                thread::spawn(keep_connected);
            }
            access_point::Event::Joined(ip) => {
                println!("Phone joined: {ip}. Set Wireless debugging to on.")
            }
            access_point::Event::Left => println!("Phone left"),
            access_point::Event::Failed(why) => bail!("Network failed: {why}"),
            access_point::Event::Stop => break,
        }
    }
    Ok(())
}
