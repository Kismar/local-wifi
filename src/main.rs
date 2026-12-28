mod access_point;
mod adb;
mod connector;
mod discovery;
mod hotspot;
mod instance;
mod passphrase;
mod qr;
mod window;

use std::{io, net::SocketAddrV4, process, sync::mpsc, thread, time::Duration};

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};

/// Time for the network to start or to stop.
const NETWORK_CHANGE: Duration = Duration::from_secs(30);

/// Connects adb to an Android phone through a Wi-Fi network that your laptop makes.
#[derive(Parser)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Start the network, show its QR code, and keep adb connected. Ctrl+C stops it.
    ///
    /// If the network is already on, this only shows its QR code again.
    Up {
        #[arg(long, default_value = "local-wifi-debug")]
        ssid: String,
        /// Share the laptop's internet with the phone (uses Windows Mobile Hotspot).
        #[arg(long)]
        internet: bool,
        /// Open a new terminal window for the network and its QR codes, and do not wait for it.
        #[arg(long)]
        window: bool,
        /// This process is in the window that `--window` opened.
        #[arg(long, hide = true)]
        in_window: bool,
    },
    /// Stop the network that `up` started, also if it operates in a different terminal.
    Stop,
    /// Show the adb ports that phones announce on the network.
    Find,
    /// Find a paired phone and connect adb to it.
    Connect,
    /// Show the phone screen on the laptop with scrcpy.
    Mirror {
        /// More scrcpy options, for example: mirror -- --video-buffer=100
        #[arg(last = true)]
        scrcpy_args: Vec<String>,
    },
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Up {
            ssid,
            internet,
            in_window: true,
            ..
        } => {
            if let Err(e) = up(&ssid, internet, true) {
                // The window closes when the process ends, so let the user read the error.
                eprintln!("Error: {e:?}\nPress Enter to close this window.");
                let _ = io::stdin().read_line(&mut String::new());
                process::exit(1);
            }
            Ok(())
        }
        Command::Up { window: true, .. } => {
            window::open()?;
            instance::network(NETWORK_CHANGE).context("Look at the new window for the cause")?;
            println!("The network is on. The new window shows the QR code.");
            Ok(())
        }
        Command::Up { ssid, internet, .. } => up(&ssid, internet, false),
        Command::Stop => {
            if instance::stop(NETWORK_CHANGE)? {
                println!("Network stopped");
            } else {
                println!("The network is not on");
            }
            Ok(())
        }
        Command::Find => {
            for s in find()? {
                println!("{}  {}", s.addr, s.instance);
            }
            Ok(())
        }
        Command::Connect => connect(),
        Command::Mirror { scrcpy_args } => mirror(&scrcpy_args),
    }
}

fn connect() -> Result<()> {
    // The laptop gets its address some seconds after the network starts.
    if instance::is_running()? {
        discovery::wait_until_ready(NETWORK_CHANGE)?;
    }
    let mut connector = connector::Connector::default();
    for _ in 0..3 {
        connector.step()?;
        if !connector.connected.is_empty() {
            for (ip, addr) in &connector.connected {
                println!("Ready: {}", connector::with_name(*ip, addr));
            }
            return Ok(());
        }
    }
    bail!("Cannot connect. Is Wireless debugging on? To pair a phone, use: local-wifi up")
}

/// Runs until the user closes the scrcpy window.
fn mirror(scrcpy_args: &[String]) -> Result<()> {
    let addr = match online_phone()? {
        Some(addr) => addr,
        None => {
            connect()?;
            online_phone()?.context("The phone disconnected")?
        }
    };
    println!("Mirroring {addr}");
    // The user's options come last, because scrcpy uses the last value of an option.
    let status = process::Command::new("scrcpy")
        .arg(format!("--serial={addr}"))
        .args(["--max-size=1280", "--max-fps=60", "--video-bit-rate=4M"])
        .args(scrcpy_args)
        .status()
        .context("Cannot run scrcpy. Is it in PATH? Install: winget install Genymobile.scrcpy")?;
    if !status.success() {
        bail!("scrcpy stopped with an error ({status})");
    }
    Ok(())
}

/// The first phone on the local network that adb is connected to.
fn online_phone() -> Result<Option<SocketAddrV4>> {
    Ok(adb::devices()?
        .into_iter()
        .find(|d| d.online && discovery::is_local(*d.addr.ip()))
        .map(|d| d.addr))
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
            .and_then(|()| connector.pair_if_necessary())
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

/// Windows can give a MAC address if it does not know the IP address.
fn phone(address: &str) -> String {
    match address.parse() {
        Ok(ip) => connector::with_name(ip, ip),
        Err(_) => address.to_owned(),
    }
}

fn show_network(ssid: &str, pass: &str) -> Result<()> {
    println!("{}", qr::render(&qr::wifi(ssid, pass))?);
    println!("SSID: {ssid}\nPassphrase: {pass}");
    Ok(())
}

/// Shows the QR code of the network that a different process started.
fn show_running(in_window: bool) -> Result<()> {
    let (ssid, pass) = instance::network(NETWORK_CHANGE)?;
    show_network(&ssid, &pass)?;
    println!(
        "The network is already on. To start it with other options, first run: local-wifi stop"
    );
    if in_window {
        println!("You can close this window after the scan.");
        while instance::is_running()? {
            thread::sleep(Duration::from_secs(1));
        }
    }
    Ok(())
}

fn up(ssid: &str, internet: bool, in_window: bool) -> Result<()> {
    // The network stops before this goes out of scope, so `stop` can wait for it.
    let Some(instance) = instance::Instance::claim()? else {
        return show_running(in_window);
    };
    let pass = passphrase::load_or_create()?;
    let (tx, rx) = mpsc::channel();
    let stop = tx.clone();
    instance.on_stop(move || {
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
    show_network(ssid, &pass)?;
    println!("Press Ctrl+C to stop.");

    for event in rx {
        match event {
            access_point::Event::Started => {
                println!("Network started");
                instance.publish(ssid, &pass)?;
                thread::spawn(keep_connected);
            }
            access_point::Event::Joined(ip) => {
                println!(
                    "Phone joined: {}. Set Wireless debugging to on.",
                    phone(&ip)
                )
            }
            access_point::Event::Left(ip) => println!("Phone left: {}", phone(&ip)),
            access_point::Event::Failed(why) => bail!("Network failed: {why}"),
            access_point::Event::Stop => break,
        }
    }
    Ok(())
}
