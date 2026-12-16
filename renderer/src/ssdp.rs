// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! SSDP: how control points find the renderer. It answers M-SEARCH on 239.255.255.250:1900 and announces itself
//! (`ssdp:alive`) at start and every few minutes, and says goodbye (`ssdp:byebye`) when it stops.

use std::io;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use socket2::{Domain, Protocol, Socket, Type};

use crate::description::{DEVICE_TYPE, SERVICES};

pub const MULTICAST: Ipv4Addr = Ipv4Addr::new(239, 255, 255, 250);
pub const PORT: u16 = 1900;
/// How long control points may keep the announcement; it is repeated well before.
pub const MAX_AGE: u64 = 1800;
const REPEAT: Duration = Duration::from_secs(600);

/// The SERVER / USER-AGENT string.
pub fn server_string() -> String {
    format!("Linux UPnP/1.0 PsalmRenderer/{}", env!("CARGO_PKG_VERSION"))
}

/// Every notification type of the device with its USN: root device, the device itself, its type and its services.
pub fn targets(udn: &str) -> Vec<(String, String)> {
    let mut t = vec![
        ("upnp:rootdevice".to_owned(), format!("{udn}::upnp:rootdevice")),
        (udn.to_owned(), udn.to_owned()),
        (DEVICE_TYPE.to_owned(), format!("{udn}::{DEVICE_TYPE}")),
    ];
    for s in &SERVICES {
        t.push((s.service_type.to_owned(), format!("{udn}::{}", s.service_type)));
    }
    t
}

/// The answers to an M-SEARCH for `st`; empty if the renderer is not what is searched.
pub fn search_responses(st: &str, udn: &str, location: &str) -> Vec<String> {
    let st = st.trim();
    targets(udn)
        .into_iter()
        .filter(|(nt, _)| st == "ssdp:all" || nt == st)
        .map(|(nt, usn)| {
            format!(
                "HTTP/1.1 200 OK\r\nCACHE-CONTROL: max-age={MAX_AGE}\r\nEXT:\r\nLOCATION: {location}\r\nSERVER: {}\r\nST: {nt}\r\nUSN: {usn}\r\n\r\n",
                server_string()
            )
        })
        .collect()
}

/// The `NOTIFY` messages for `nts` (`ssdp:alive` or `ssdp:byebye`).
pub fn notifications(nts: &str, udn: &str, location: &str) -> Vec<String> {
    targets(udn)
        .into_iter()
        .map(|(nt, usn)| {
            if nts == "ssdp:byebye" {
                format!("NOTIFY * HTTP/1.1\r\nHOST: {MULTICAST}:{PORT}\r\nNT: {nt}\r\nNTS: ssdp:byebye\r\nUSN: {usn}\r\n\r\n")
            } else {
                format!(
                    "NOTIFY * HTTP/1.1\r\nHOST: {MULTICAST}:{PORT}\r\nCACHE-CONTROL: max-age={MAX_AGE}\r\nLOCATION: {location}\r\n\
                     NT: {nt}\r\nNTS: ssdp:alive\r\nSERVER: {}\r\nUSN: {usn}\r\n\r\n",
                    server_string()
                )
            }
        })
        .collect()
}

/// The search target of an M-SEARCH request, if `datagram` is one.
pub fn parse_search(datagram: &str) -> Option<String> {
    let mut lines = datagram.split("\r\n");
    if !lines.next()?.trim().eq_ignore_ascii_case("M-SEARCH * HTTP/1.1") {
        return None;
    }
    let mut st = None;
    let mut man = false;
    for line in lines {
        let Some((k, v)) = line.split_once(':') else { continue };
        match k.trim().to_ascii_uppercase().as_str() {
            "ST" => st = Some(v.trim().to_owned()),
            "MAN" => man = v.trim().trim_matches('"') == "ssdp:discover",
            _ => {}
        }
    }
    if man { st } else { None }
}

/// The IPv4 address the host uses towards the LAN (the interface of the multicast route).
pub fn default_ipv4() -> Option<Ipv4Addr> {
    for probe in [SocketAddr::from((MULTICAST, PORT)), SocketAddr::from(([192, 0, 2, 1], 9))] {
        let s = UdpSocket::bind("0.0.0.0:0").ok()?;
        if s.connect(probe).is_ok()
            && let Ok(SocketAddr::V4(a)) = s.local_addr()
            && !a.ip().is_unspecified()
        {
            return Some(*a.ip());
        }
    }
    None
}

pub struct Ssdp {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    send: UdpSocket,
    udn: String,
    location: String,
}

impl Ssdp {
    /// Joins the SSDP group on the interface with address `ip`, announces the device and answers searches until
    /// dropped.
    pub fn start(ip: Ipv4Addr, udn: &str, location: &str) -> io::Result<Ssdp> {
        let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
        socket.set_reuse_address(true)?;
        #[cfg(unix)]
        socket.set_reuse_port(true)?;
        socket.bind(&SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, PORT).into())?;
        socket.join_multicast_v4(&MULTICAST, &ip)?;
        socket.set_read_timeout(Some(Duration::from_millis(500)))?;
        let listen: UdpSocket = socket.into();

        let send = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
        send.set_multicast_if_v4(&ip)?;
        send.set_multicast_ttl_v4(2)?;
        send.bind(&SocketAddrV4::new(ip, 0).into())?;
        let send: UdpSocket = send.into();

        let stop = Arc::new(AtomicBool::new(false));
        let (udn_t, location_t, stop_t, send_t) = (udn.to_owned(), location.to_owned(), stop.clone(), send.try_clone()?);
        let thread = thread::spawn(move || serve(listen, send_t, &udn_t, &location_t, &stop_t));
        Ok(Ssdp { stop, thread: Some(thread), send, udn: udn.to_owned(), location: location.to_owned() })
    }

    fn announce(&self, nts: &str) {
        announce(&self.send, nts, &self.udn, &self.location);
    }
}

impl Drop for Ssdp {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        self.announce("ssdp:byebye");
    }
}

fn announce(send: &UdpSocket, nts: &str, udn: &str, location: &str) {
    let to = SocketAddr::from((MULTICAST, PORT));
    for msg in notifications(nts, udn, location) {
        let _ = send.send_to(msg.as_bytes(), to);
    }
}

fn serve(listen: UdpSocket, send: UdpSocket, udn: &str, location: &str, stop: &AtomicBool) {
    // Three announcements at start (UDP gets lost), then one every REPEAT.
    for _ in 0..3 {
        announce(&send, "ssdp:alive", udn, location);
        thread::sleep(Duration::from_millis(150));
    }
    let mut next_announce = Instant::now() + REPEAT;
    let mut buf = [0u8; 2048];
    while !stop.load(Ordering::Acquire) {
        if Instant::now() >= next_announce {
            announce(&send, "ssdp:alive", udn, location);
            next_announce = Instant::now() + REPEAT;
        }
        let (n, from) = match listen.recv_from(&mut buf) {
            Ok(r) => r,
            Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => continue,
            Err(e) => {
                eprintln!("psalm-renderer: ssdp: {e}");
                thread::sleep(Duration::from_secs(1));
                continue;
            }
        };
        let Ok(text) = std::str::from_utf8(&buf[..n]) else { continue };
        let Some(st) = parse_search(text) else { continue };
        for answer in search_responses(&st, udn, location) {
            let _ = send.send_to(answer.as_bytes(), from);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const UDN: &str = "uuid:11111111-2222-5333-8444-555555555555";

    #[test]
    fn parses_m_search() {
        let m = "M-SEARCH * HTTP/1.1\r\nHOST: 239.255.255.250:1900\r\nMAN: \"ssdp:discover\"\r\nMX: 2\r\nST: urn:schemas-upnp-org:device:MediaRenderer:1\r\n\r\n";
        assert_eq!(parse_search(m).as_deref(), Some("urn:schemas-upnp-org:device:MediaRenderer:1"));
        assert_eq!(parse_search("NOTIFY * HTTP/1.1\r\nNT: x\r\n\r\n"), None);
        assert_eq!(parse_search("M-SEARCH * HTTP/1.1\r\nST: ssdp:all\r\n\r\n"), None, "MAN is required");
    }

    #[test]
    fn answers_only_what_is_searched() {
        let loc = "http://192.168.1.2:49494/description.xml";
        assert_eq!(search_responses("ssdp:all", UDN, loc).len(), 6);
        let r = search_responses("urn:schemas-upnp-org:service:AVTransport:1", UDN, loc);
        assert_eq!(r.len(), 1);
        assert!(r[0].contains(&format!("USN: {UDN}::urn:schemas-upnp-org:service:AVTransport:1\r\n")));
        assert!(r[0].contains(&format!("LOCATION: {loc}\r\n")));
        assert_eq!(search_responses(UDN, UDN, loc).len(), 1);
        assert!(search_responses("urn:schemas-upnp-org:device:MediaServer:1", UDN, loc).is_empty());
    }

    #[test]
    fn byebye_has_no_location() {
        let b = notifications("ssdp:byebye", UDN, "http://x/");
        assert_eq!(b.len(), 6);
        assert!(b.iter().all(|m| m.contains("NTS: ssdp:byebye") && !m.contains("LOCATION")));
    }
}
