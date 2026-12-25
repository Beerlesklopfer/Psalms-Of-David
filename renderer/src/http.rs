// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The HTTP side of the device: descriptions, SOAP control of the three services, and event subscriptions.

use std::io::{self, Read};
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use tiny_http::{Header, Request, Response};

use crate::description::{self, AV_TRANSPORT, CONNECTION_MANAGER, RENDERING_CONTROL};
use crate::gena::Events;
use crate::media::{SINK_PROTOCOLS, format_time};
use crate::player::{Fault, Player};
use crate::soap::{self, Action};
use crate::ssdp::server_string;

const WORKERS: usize = 4;
/// Largest SOAP request read (DIDL-Lite of one item is a few kilobytes).
const MAX_BODY: u64 = 1 << 20;
/// What AVTransport answers for a counter it does not keep.
const NOT_IMPLEMENTED_COUNT: &str = "2147483647";

const INVALID_ACTION: Fault = Fault(401, "Invalid Action");
const INVALID_ARGS: Fault = Fault(402, "Invalid Args");
const INVALID_INSTANCE: Fault = Fault(718, "Invalid InstanceID");
const INVALID_CONNECTION: Fault = Fault(706, "Invalid connection reference");

pub struct Context {
    pub player: Arc<Player>,
    pub events: Arc<Events>,
    pub friendly_name: String,
    pub udn: String,
}

pub struct HttpServer {
    server: Arc<tiny_http::Server>,
    stop: Arc<AtomicBool>,
    workers: Vec<JoinHandle<()>>,
    pub port: u16,
}

impl HttpServer {
    pub fn start(addr: SocketAddr, ctx: Arc<Context>) -> io::Result<HttpServer> {
        let server = Arc::new(tiny_http::Server::http(addr).map_err(io::Error::other)?);
        let port = server.server_addr().to_ip().map(|a| a.port()).unwrap_or(addr.port());
        let stop = Arc::new(AtomicBool::new(false));
        let workers = (0..WORKERS)
            .map(|_| {
                let (server, stop, ctx) = (server.clone(), stop.clone(), ctx.clone());
                thread::spawn(move || {
                    while !stop.load(Ordering::Acquire) {
                        match server.recv_timeout(Duration::from_millis(500)) {
                            Ok(Some(request)) => handle(request, &ctx),
                            Ok(None) => {}
                            Err(e) => {
                                eprintln!("psalm-renderer: http: {e}");
                                thread::sleep(Duration::from_millis(200));
                            }
                        }
                    }
                })
            })
            .collect();
        Ok(HttpServer { server, stop, workers, port })
    }
}

impl Drop for HttpServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        for _ in 0..WORKERS {
            self.server.unblock();
        }
        for w in self.workers.drain(..) {
            let _ = w.join();
        }
    }
}

fn header(request: &Request, name: &str) -> Option<String> {
    request.headers().iter().find(|h| h.field.as_str().as_str().eq_ignore_ascii_case(name)).map(|h| h.value.as_str().to_owned())
}

fn h(name: &str, value: &str) -> Header {
    Header::from_bytes(name.as_bytes(), value.as_bytes()).expect("header names and values are ASCII")
}

fn xml(body: String, status: u16) -> Response<io::Cursor<Vec<u8>>> {
    Response::from_string(body)
        .with_status_code(status)
        .with_header(h("Content-Type", "text/xml; charset=\"utf-8\""))
        .with_header(h("Server", &server_string()))
}

fn empty(status: u16) -> Response<io::Empty> {
    Response::empty(status).with_header(h("Server", &server_string()))
}

fn handle(mut request: Request, ctx: &Context) {
    let method = request.method().as_str().to_ascii_uppercase();
    let path = request.url().split('?').next().unwrap_or("").to_owned();
    let result = match (method.as_str(), path.as_str()) {
        ("GET" | "HEAD", "/description.xml") => request.respond(xml(description::device(&ctx.friendly_name, &ctx.udn), 200)),
        ("GET" | "HEAD", p) if p.ends_with("/scpd.xml") => match description::service_for(p).map(|s| s.service_type) {
            Some(AV_TRANSPORT) => request.respond(xml(description::av_transport(), 200)),
            Some(RENDERING_CONTROL) => request.respond(xml(description::rendering_control(), 200)),
            Some(CONNECTION_MANAGER) => request.respond(xml(description::connection_manager(), 200)),
            _ => request.respond(empty(404)),
        },
        ("POST", p) if p.ends_with("/control") => match description::service_for(p) {
            Some(service) => {
                let mut body = String::new();
                let read = request.as_reader().take(MAX_BODY).read_to_string(&mut body);
                let soap_action = header(&request, "SOAPACTION");
                let answer = match (read, soap::parse_action(&body, soap_action.as_deref())) {
                    (Ok(_), Some(action)) => control(ctx, service.service_type, &action)
                        .map(|args| soap::response(service.service_type, &action.name, &args)),
                    _ => Err(INVALID_ACTION),
                };
                match answer {
                    Ok(body) => request.respond(xml(body, 200).with_header(h("EXT", ""))),
                    Err(Fault(code, text)) => request.respond(xml(soap::fault(code, text), 500)),
                }
            }
            None => request.respond(empty(404)),
        },
        ("SUBSCRIBE", p) if p.ends_with("/event") => subscribe(request, ctx, p),
        ("UNSUBSCRIBE", p) if p.ends_with("/event") => {
            let ok = header(&request, "SID").is_some_and(|sid| ctx.events.unsubscribe(sid.trim()));
            request.respond(empty(if ok { 200 } else { 412 }))
        }
        _ => request.respond(empty(404)),
    };
    if let Err(e) = result {
        eprintln!("psalm-renderer: answer to {method} {path}: {e}");
    }
}

fn subscribe(request: Request, ctx: &Context, path: &str) -> io::Result<()> {
    let Some(service) = description::service_for(path) else { return request.respond(empty(404)) };
    let timeout = header(&request, "TIMEOUT");
    if let Some(sid) = header(&request, "SID") {
        if header(&request, "CALLBACK").is_some() || header(&request, "NT").is_some() {
            return request.respond(empty(400));
        }
        return match ctx.events.renew(sid.trim(), timeout.as_deref()) {
            Some(granted) => request.respond(
                empty(200).with_header(h("SID", sid.trim())).with_header(h("TIMEOUT", &format!("Second-{}", granted.as_secs()))),
            ),
            None => request.respond(empty(412)),
        };
    }
    let (Some(callback), Some(nt)) = (header(&request, "CALLBACK"), header(&request, "NT")) else {
        return request.respond(empty(412));
    };
    if nt.trim() != "upnp:event" {
        return request.respond(empty(412));
    }
    let Some((sid, granted)) = ctx.events.subscribe(service.path, &callback, timeout.as_deref()) else {
        return request.respond(empty(412));
    };
    request.respond(empty(200).with_header(h("SID", &sid)).with_header(h("TIMEOUT", &format!("Second-{}", granted.as_secs()))))?;
    // The initial event carries the whole evented state.
    ctx.events.notify_one(&sid, &initial_event(&ctx.player, service.service_type));
    Ok(())
}

/// The evented variables of a service with their current values.
pub fn initial_event(player: &Player, service_type: &str) -> Vec<(&'static str, String)> {
    match service_type {
        AV_TRANSPORT => vec![("LastChange", player.av_transport_last_change())],
        RENDERING_CONTROL => vec![("LastChange", player.rendering_control_last_change())],
        _ => vec![
            ("SourceProtocolInfo", String::new()),
            ("SinkProtocolInfo", SINK_PROTOCOLS.join(",")),
            ("CurrentConnectionIDs", "0".into()),
        ],
    }
}

type Answer = Result<Vec<(&'static str, String)>, Fault>;

fn control(ctx: &Context, service_type: &str, action: &Action) -> Answer {
    if let Some(id) = action.arg("InstanceID")
        && id.trim() != "0"
    {
        return Err(INVALID_INSTANCE);
    }
    match service_type {
        AV_TRANSPORT => av_transport(&ctx.player, action),
        RENDERING_CONTROL => rendering_control(&ctx.player, action),
        CONNECTION_MANAGER => connection_manager(action),
        _ => Err(INVALID_ACTION),
    }
}

fn av_transport(p: &Arc<Player>, a: &Action) -> Answer {
    let none = || Ok(vec![]);
    match a.name.as_str() {
        "SetAVTransportURI" => {
            let uri = a.arg("CurrentURI").ok_or(INVALID_ARGS)?;
            p.set_uri(uri, a.arg("CurrentURIMetaData").unwrap_or(""))?;
            none()
        }
        "SetNextAVTransportURI" => {
            let uri = a.arg("NextURI").ok_or(INVALID_ARGS)?;
            p.set_next_uri(uri, a.arg("NextURIMetaData").unwrap_or(""))?;
            none()
        }
        "Play" => p.play().and_then(|_| none()),
        "Pause" => p.pause().and_then(|_| none()),
        "Stop" => p.stop().and_then(|_| none()),
        "Next" => p.next().and_then(|_| none()),
        "Previous" => p.previous().and_then(|_| none()),
        "Seek" => {
            p.seek(a.arg("Unit").ok_or(INVALID_ARGS)?, a.arg("Target").ok_or(INVALID_ARGS)?)?;
            none()
        }
        "GetTransportInfo" => {
            let (transport, error) = p.transport_info();
            Ok(vec![
                ("CurrentTransportState", transport.as_str().into()),
                ("CurrentTransportStatus", if error { "ERROR_OCCURRED" } else { "OK" }.into()),
                ("CurrentSpeed", "1".into()),
            ])
        }
        "GetMediaInfo" => {
            let (uri, meta, next_uri, next_meta) = p.media();
            let (_, duration) = p.position();
            Ok(vec![
                ("NrTracks", if uri.is_empty() { "0" } else { "1" }.into()),
                ("MediaDuration", duration.map(format_time).unwrap_or_else(|| "0:00:00".into())),
                ("CurrentURI", uri.clone()),
                ("CurrentURIMetaData", meta),
                ("NextURI", next_uri),
                ("NextURIMetaData", next_meta),
                ("PlayMedium", if uri.is_empty() { "NONE" } else { "NETWORK" }.into()),
                ("RecordMedium", "NOT_IMPLEMENTED".into()),
                ("WriteStatus", "NOT_IMPLEMENTED".into()),
            ])
        }
        "GetPositionInfo" => {
            let (uri, meta, _, _) = p.media();
            let (position, duration) = p.position();
            let at = format_time(position);
            Ok(vec![
                ("Track", if uri.is_empty() { "0" } else { "1" }.into()),
                ("TrackDuration", duration.map(format_time).unwrap_or_else(|| "0:00:00".into())),
                ("TrackMetaData", meta),
                ("TrackURI", uri),
                ("RelTime", at.clone()),
                ("AbsTime", at),
                ("RelCount", NOT_IMPLEMENTED_COUNT.into()),
                ("AbsCount", NOT_IMPLEMENTED_COUNT.into()),
            ])
        }
        "GetDeviceCapabilities" => Ok(vec![
            ("PlayMedia", "NETWORK".into()),
            ("RecMedia", "NOT_IMPLEMENTED".into()),
            ("RecQualityModes", "NOT_IMPLEMENTED".into()),
        ]),
        "GetTransportSettings" => Ok(vec![("PlayMode", "NORMAL".into()), ("RecQualityMode", "NOT_IMPLEMENTED".into())]),
        "GetCurrentTransportActions" => Ok(vec![("Actions", p.actions())]),
        _ => Err(INVALID_ACTION),
    }
}

fn rendering_control(p: &Player, a: &Action) -> Answer {
    match a.name.as_str() {
        "GetVolume" => Ok(vec![("CurrentVolume", p.volume().to_string())]),
        "SetVolume" => {
            let v: u8 = a.arg("DesiredVolume").and_then(|v| v.trim().parse().ok()).filter(|v| *v <= 100).ok_or(INVALID_ARGS)?;
            p.set_volume(v);
            Ok(vec![])
        }
        "GetMute" => Ok(vec![("CurrentMute", if p.mute() { "1" } else { "0" }.into())]),
        "SetMute" => {
            let mute = match a.arg("DesiredMute").map(|m| m.trim().to_ascii_lowercase()).as_deref() {
                Some("1" | "true" | "yes") => true,
                Some("0" | "false" | "no") => false,
                _ => return Err(INVALID_ARGS),
            };
            p.set_mute(mute);
            Ok(vec![])
        }
        "ListPresets" => Ok(vec![("CurrentPresetNameList", "FactoryDefaults".into())]),
        "SelectPreset" if a.arg("PresetName") == Some("FactoryDefaults") => Ok(vec![]),
        "SelectPreset" => Err(Fault(701, "Invalid Name")),
        _ => Err(INVALID_ACTION),
    }
}

fn connection_manager(a: &Action) -> Answer {
    match a.name.as_str() {
        "GetProtocolInfo" => Ok(vec![("Source", String::new()), ("Sink", SINK_PROTOCOLS.join(","))]),
        "GetCurrentConnectionIDs" => Ok(vec![("ConnectionIDs", "0".into())]),
        "GetCurrentConnectionInfo" if a.arg("ConnectionID").map(str::trim) == Some("0") => Ok(vec![
            ("RcsID", "0".into()),
            ("AVTransportID", "0".into()),
            ("ProtocolInfo", String::new()),
            ("PeerConnectionManager", String::new()),
            ("PeerConnectionID", "-1".into()),
            ("Direction", "Input".into()),
            ("Status", "OK".into()),
        ]),
        "GetCurrentConnectionInfo" => Err(INVALID_CONNECTION),
        _ => Err(INVALID_ACTION),
    }
}
