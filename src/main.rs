mod access_point;
mod adb;
mod discovery;
mod passphrase;
mod qr;

use std::{sync::mpsc, time::Duration};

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
    /// Start the network and show its QR code. Ctrl+C stops it.
    Up {
        #[arg(long, default_value = "local-wifi-debug")]
        ssid: String,
    },
    /// Show the adb ports that phones announce on the network.
    Find,
    /// Find a paired phone and connect adb to it.
    Connect,
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Up { ssid } => up(&ssid),
        Command::Find => {
            for s in find()? {
                println!("{}  {}", s.addr, s.instance);
            }
            Ok(())
        }
        Command::Connect => {
            for s in find()? {
                if adb::connect(s.addr)? {
                    println!("Connected to {}", s.addr);
                    return Ok(());
                }
            }
            bail!("No port accepted the connection. Is the phone paired?")
        }
    }
}

fn find() -> Result<Vec<discovery::Service>> {
    let found = discovery::find(discovery::CONNECT, Duration::from_secs(3))?;
    if found.is_empty() {
        bail!("No phone found. Set Wireless debugging to on.");
    }
    Ok(found)
}

fn up(ssid: &str) -> Result<()> {
    let pass = passphrase::load_or_create()?;
    let (tx, rx) = mpsc::channel();
    let stop = tx.clone();
    ctrlc::set_handler(move || {
        let _ = stop.send(access_point::Event::Stop);
    })?;

    let _ap = access_point::AccessPoint::start(ssid, &pass, tx)?;
    println!("{}", qr::render(&qr::wifi(ssid, &pass))?);
    println!("SSID: {ssid}\nPassphrase: {pass}\nPress Ctrl+C to stop.");

    for event in rx {
        match event {
            access_point::Event::Started => println!("Network started"),
            access_point::Event::Joined(ip) => println!("Phone joined: {ip}"),
            access_point::Event::Left => println!("Phone left"),
            access_point::Event::Failed(why) => bail!("Network failed: {why}"),
            access_point::Event::Stop => break,
        }
    }
    Ok(())
}
