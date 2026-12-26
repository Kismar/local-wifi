//! Small mDNS client. adb's own search does not find phones on this network,
//! so this sends the query directly from the laptop's address on it.

use std::{
    collections::BTreeMap,
    net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpStream, UdpSocket},
    sync::LazyLock,
    thread,
    time::{Duration, Instant},
};

use anyhow::{Context, Result};
use socket2::{Domain, Socket, Type};

pub const CONNECT: &str = "_adb-tls-connect._tcp.local";
pub const PAIRING: &str = "_adb-tls-pairing._tcp.local";

/// The laptop's address on the networks that Windows makes. An administrator can change it.
static LAPTOP: LazyLock<Ipv4Addr> = LazyLock::new(|| {
    windows_registry::LOCAL_MACHINE
        .open(r"SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters")
        .and_then(|key| key.get_string("ScopeAddress"))
        .ok()
        .and_then(|address| address.parse().ok())
        .unwrap_or(Ipv4Addr::new(192, 168, 137, 1)) // the Windows default
});
const MDNS: SocketAddrV4 = SocketAddrV4::new(Ipv4Addr::new(224, 0, 0, 251), 5353);

const TYPE_PTR: u16 = 12;
const TYPE_SRV: u16 = 33;

pub fn is_local(ip: Ipv4Addr) -> bool {
    ip.octets()[..3] == LAPTOP.octets()[..3]
}

#[derive(Debug, PartialEq)]
pub struct Service {
    pub instance: String,
    pub addr: SocketAddrV4,
}

/// Windows gives the address to the adapter a short time after the network starts.
pub fn wait_until_ready(timeout: Duration) -> Result<()> {
    let end = Instant::now() + timeout;
    loop {
        match open_socket() {
            Err(_) if Instant::now() < end => thread::sleep(Duration::from_millis(250)),
            result => return result.map(drop),
        }
    }
}

/// Phones can announce ports that are already closed.
pub fn is_open(addr: SocketAddrV4) -> bool {
    TcpStream::connect_timeout(&addr.into(), Duration::from_secs(2)).is_ok()
}

fn open_socket() -> Result<UdpSocket> {
    let socket = Socket::new(Domain::IPV4, Type::DGRAM, None)?;
    socket
        .bind(&SocketAddrV4::new(*LAPTOP, 0).into())
        .context("The local network is not on. Start it with: local-wifi up")?;
    socket.set_multicast_if_v4(&LAPTOP)?;
    socket.set_read_timeout(Some(Duration::from_millis(500)))?;
    Ok(socket.into())
}

/// Collects replies until `timeout`. A phone can announce old ports too, so try each result.
pub fn find(service: &str, timeout: Duration) -> Result<Vec<Service>> {
    let socket = open_socket()?;

    let query = query(service);
    let mut found = BTreeMap::new();
    let mut buf = [0u8; 9000];
    let end = Instant::now() + timeout;
    let mut next_query = Instant::now();
    while Instant::now() < end {
        if Instant::now() >= next_query {
            socket.send_to(&query, MDNS)?;
            next_query += Duration::from_secs(1);
        }
        if let Ok((len, SocketAddr::V4(from))) = socket.recv_from(&mut buf) {
            for (instance, port) in parse(&buf[..len], service).unwrap_or_default() {
                found.insert((*from.ip(), port), instance);
            }
        }
    }
    Ok(found
        .into_iter()
        .map(|((ip, port), instance)| Service {
            instance,
            addr: SocketAddrV4::new(ip, port),
        })
        .collect())
}

fn query(service: &str) -> Vec<u8> {
    let mut q = vec![0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    for label in service.split('.') {
        q.push(label.len() as u8);
        q.extend(label.as_bytes());
    }
    q.push(0);
    q.extend(TYPE_PTR.to_be_bytes());
    q.extend(0x8001u16.to_be_bytes()); // class IN, reply by unicast
    q
}

/// Gets (instance, port) from the SRV records. Returns None if the packet is not correct.
fn parse(packet: &[u8], service: &str) -> Option<Vec<(String, u16)>> {
    let suffix = format!(".{service}");
    let mut pos = 12;
    for _ in 0..u16_at(packet, 4)? {
        pos = name(packet, pos)?.1 + 4;
    }
    let records: usize = [6, 8, 10]
        .iter()
        .map(|&i| u16_at(packet, i).unwrap_or(0) as usize)
        .sum();
    let mut out = Vec::new();
    for _ in 0..records {
        let (owner, after) = name(packet, pos)?;
        let data = after + 10;
        if u16_at(packet, after)? == TYPE_SRV
            && let Some(instance) = owner.strip_suffix(&suffix)
        {
            out.push((instance.to_owned(), u16_at(packet, data + 4)?));
        }
        pos = data + u16_at(packet, after + 8)? as usize;
    }
    Some(out)
}

fn u16_at(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_be_bytes([*b.get(i)?, *b.get(i + 1)?]))
}

/// Reads a DNS name. Returns the name and the position after it.
fn name(b: &[u8], mut pos: usize) -> Option<(String, usize)> {
    let mut labels = Vec::new();
    let mut end = None;
    // The limit stops packets with pointers that make a loop.
    for _ in 0..128 {
        let len = *b.get(pos)? as usize;
        if len == 0 {
            return Some((labels.join("."), end.unwrap_or(pos + 1)));
        }
        if len & 0xC0 == 0xC0 {
            end.get_or_insert(pos + 2);
            pos = (u16_at(b, pos)? & 0x3FFF) as usize;
        } else {
            labels.push(String::from_utf8_lossy(b.get(pos + 1..pos + 1 + len)?).into_owned());
            pos += 1 + len;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_srv_with_compressed_name() {
        let mut p = query(CONNECT);
        p[7] = 1; // one answer
        p.extend(b"\x05phone\xC0\x0C"); // "phone" + pointer to the service name
        p.extend([0, 33, 0, 1, 0, 0, 0, 120, 0, 7, 0, 0, 0, 0]);
        p.extend(44899u16.to_be_bytes());
        p.push(0);
        assert_eq!(parse(&p, CONNECT), Some(vec![("phone".into(), 44899)]));
    }

    #[test]
    fn rejects_bad_packets() {
        assert_eq!(parse(&[0; 5], CONNECT), None);
        let mut p = vec![0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0];
        p.extend([0xC0, 12]); // pointer to itself
        assert_eq!(parse(&p, CONNECT), None);
    }
}
