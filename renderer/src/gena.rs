// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! UPnP eventing (GENA): control points subscribe to a service and get a NOTIFY with the evented state whenever it
//! changes. One sender thread delivers the notifications in order; a control point that does not answer delays the
//! others by at most the timeout.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Mutex;
use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::{Duration, Instant};

use crate::soap::escape;

/// Subscriptions last this long unless the control point asks for less.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(1800);
/// Shortest subscription granted, so that a control point cannot make the renderer forget it at once.
pub const MIN_TIMEOUT: Duration = Duration::from_secs(60);
const SEND_TIMEOUT: Duration = Duration::from_secs(2);

struct Subscription {
    service: &'static str,
    callbacks: Vec<String>,
    seq: u32,
    expires: Instant,
}

struct Job {
    sid: String,
    callbacks: Vec<String>,
    seq: u32,
    body: String,
}

pub struct Events {
    subs: Mutex<HashMap<String, Subscription>>,
    tx: Mutex<Sender<Job>>,
}

impl Default for Events {
    fn default() -> Self {
        Self::new()
    }
}

impl Events {
    pub fn new() -> Events {
        let (tx, rx) = mpsc::channel::<Job>();
        thread::spawn(move || {
            for job in rx {
                for url in &job.callbacks {
                    match send_notify(url, &job.sid, job.seq, &job.body) {
                        Ok(()) => break,
                        Err(e) => eprintln!("psalm-renderer: event to {url} failed: {e}"),
                    }
                }
            }
        });
        Events { subs: Mutex::new(HashMap::new()), tx: Mutex::new(tx) }
    }

    /// A new subscription to `service` (its path, e.g. `/AVTransport`). `callback` is the CALLBACK header
    /// (`<http://…><http://…>`). Returns the SID and the granted timeout, or `None` if no usable URL was given.
    pub fn subscribe(&self, service: &'static str, callback: &str, timeout: Option<&str>) -> Option<(String, Duration)> {
        let callbacks: Vec<String> = callback
            .split('<')
            .filter_map(|p| p.split('>').next())
            .map(str::trim)
            .filter(|u| u.starts_with("http://"))
            .map(str::to_owned)
            .collect();
        if callbacks.is_empty() {
            return None;
        }
        let granted = granted(timeout);
        let sid = format!("uuid:{}", uuid::Uuid::new_v4());
        let mut subs = self.subs.lock().unwrap_or_else(|e| e.into_inner());
        subs.retain(|_, s| s.expires > Instant::now());
        subs.insert(sid.clone(), Subscription { service, callbacks, seq: 0, expires: Instant::now() + granted });
        Some((sid, granted))
    }

    /// Renews a subscription; `None` if the SID is unknown or has expired.
    pub fn renew(&self, sid: &str, timeout: Option<&str>) -> Option<Duration> {
        let mut subs = self.subs.lock().unwrap_or_else(|e| e.into_inner());
        let s = subs.get_mut(sid)?;
        if s.expires <= Instant::now() {
            subs.remove(sid);
            return None;
        }
        let granted = granted(timeout);
        s.expires = Instant::now() + granted;
        Some(granted)
    }

    pub fn unsubscribe(&self, sid: &str) -> bool {
        self.subs.lock().unwrap_or_else(|e| e.into_inner()).remove(sid).is_some()
    }

    /// Sends `properties` (name, unescaped value) to every subscriber of `service`.
    pub fn notify(&self, service: &str, properties: &[(&str, String)]) {
        let body = property_set(properties);
        let mut subs = self.subs.lock().unwrap_or_else(|e| e.into_inner());
        subs.retain(|_, s| s.expires > Instant::now());
        let tx = self.tx.lock().unwrap_or_else(|e| e.into_inner());
        for (sid, s) in subs.iter_mut().filter(|(_, s)| s.service == service) {
            let _ = tx.send(Job { sid: sid.clone(), callbacks: s.callbacks.clone(), seq: s.seq, body: body.clone() });
            s.seq = s.seq.checked_add(1).unwrap_or(1);
        }
    }

    /// Sends `properties` to one subscriber: the initial event right after SUBSCRIBE.
    pub fn notify_one(&self, sid: &str, properties: &[(&str, String)]) {
        let mut subs = self.subs.lock().unwrap_or_else(|e| e.into_inner());
        let Some(s) = subs.get_mut(sid) else { return };
        let job = Job { sid: sid.to_owned(), callbacks: s.callbacks.clone(), seq: s.seq, body: property_set(properties) };
        s.seq = s.seq.checked_add(1).unwrap_or(1);
        let _ = self.tx.lock().unwrap_or_else(|e| e.into_inner()).send(job);
    }

    /// Number of live subscriptions (for tests and the log).
    pub fn count(&self) -> usize {
        let subs = self.subs.lock().unwrap_or_else(|e| e.into_inner());
        subs.values().filter(|s| s.expires > Instant::now()).count()
    }
}

/// The granted timeout for a TIMEOUT header (`Second-1800`, `Second-infinite`).
fn granted(timeout: Option<&str>) -> Duration {
    let asked = timeout
        .and_then(|t| t.trim().strip_prefix("Second-").or_else(|| t.trim().strip_prefix("second-")))
        .and_then(|s| s.parse::<u64>().ok())
        .map(Duration::from_secs)
        .unwrap_or(DEFAULT_TIMEOUT);
    asked.clamp(MIN_TIMEOUT, DEFAULT_TIMEOUT)
}

/// The body of an event: `<e:propertyset>` with one `<e:property>` per variable.
pub fn property_set(properties: &[(&str, String)]) -> String {
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<e:propertyset xmlns:e=\"urn:schemas-upnp-org:event-1-0\">");
    for (name, value) in properties {
        out.push_str(&format!("<e:property><{name}>{}</{name}></e:property>", escape(value)));
    }
    out.push_str("</e:propertyset>");
    out
}

/// Delivers one NOTIFY over plain HTTP/1.1. Callback URLs are on the LAN and never HTTPS.
fn send_notify(url: &str, sid: &str, seq: u32, body: &str) -> Result<(), String> {
    let rest = url.strip_prefix("http://").ok_or("not an http URL")?;
    let (host, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    let target = if host.contains(':') && !host.ends_with(']') { host.to_owned() } else { format!("{host}:80") };
    let addr = target.to_socket_addrs().map_err(|e| e.to_string())?.next().ok_or("no address")?;
    let mut stream = TcpStream::connect_timeout(&addr, SEND_TIMEOUT).map_err(|e| e.to_string())?;
    stream.set_write_timeout(Some(SEND_TIMEOUT)).map_err(|e| e.to_string())?;
    stream.set_read_timeout(Some(SEND_TIMEOUT)).map_err(|e| e.to_string())?;
    let request = format!(
        "NOTIFY {path} HTTP/1.1\r\nHOST: {host}\r\nCONTENT-TYPE: text/xml; charset=\"utf-8\"\r\nNT: upnp:event\r\n\
         NTS: upnp:propchange\r\nSID: {sid}\r\nSEQ: {seq}\r\nCONTENT-LENGTH: {}\r\nCONNECTION: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(request.as_bytes()).map_err(|e| e.to_string())?;
    let mut status = [0u8; 12];
    stream.read_exact(&mut status).map_err(|e| e.to_string())?;
    let line = String::from_utf8_lossy(&status);
    if line.starts_with("HTTP/1.") && line[9..].starts_with('2') { Ok(()) } else { Err(format!("answer {line}")) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn timeouts() {
        assert_eq!(granted(Some("Second-300")), Duration::from_secs(300));
        assert_eq!(granted(Some("Second-5")), MIN_TIMEOUT);
        assert_eq!(granted(Some("Second-infinite")), DEFAULT_TIMEOUT);
        assert_eq!(granted(None), DEFAULT_TIMEOUT);
    }

    #[test]
    fn subscribe_renew_unsubscribe() {
        let e = Events::new();
        assert!(e.subscribe("/AVTransport", "no url", None).is_none());
        let (sid, t) = e.subscribe("/AVTransport", "<http://127.0.0.1:9/a><http://127.0.0.1:9/b>", Some("Second-120")).unwrap();
        assert!(sid.starts_with("uuid:"));
        assert_eq!(t, Duration::from_secs(120));
        assert_eq!(e.renew(&sid, Some("Second-600")), Some(Duration::from_secs(600)));
        assert!(e.unsubscribe(&sid));
        assert!(e.renew(&sid, None).is_none());
    }

    #[test]
    fn delivers_notify_with_sid_and_seq() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let e = Events::new();
        let (sid, _) = e.subscribe("/RenderingControl", &format!("<http://127.0.0.1:{port}/ev>"), None).unwrap();
        e.notify_one(&sid, &[("LastChange", "<Event/>".into())]);
        e.notify("/RenderingControl", &[("LastChange", "<Event2/>".into())]);
        for expected_seq in 0..2 {
            let (mut s, _) = listener.accept().unwrap();
            s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            let mut req = Vec::new();
            let mut buf = [0u8; 4096];
            loop {
                let n = s.read(&mut buf).unwrap();
                req.extend_from_slice(&buf[..n]);
                let text = String::from_utf8_lossy(&req);
                if let Some(h) = text.find("\r\n\r\n") {
                    let len: usize = text.lines().find_map(|l| l.strip_prefix("CONTENT-LENGTH: ")).unwrap().trim().parse().unwrap();
                    if req.len() >= h + 4 + len {
                        break;
                    }
                }
            }
            s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n").unwrap();
            let text = String::from_utf8_lossy(&req);
            assert!(text.starts_with("NOTIFY /ev HTTP/1.1\r\n"));
            assert!(text.contains(&format!("SID: {sid}\r\n")));
            assert!(text.contains(&format!("SEQ: {expected_seq}\r\n")));
            assert!(text.contains("<LastChange>&lt;Event"));
        }
    }
}
