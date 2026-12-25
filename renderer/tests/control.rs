// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The renderer driven like a control point drives it: SOAP over HTTP against a renderer on the null output, with a
//! small HTTP server that hands out a generated WAV file.

use std::io::Cursor;
use std::net::Ipv4Addr;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use psalm_audio::{Engine, NullMode, NullOptions};
use psalm_renderer::{Config, Renderer};

/// A 16-bit stereo WAV of `seconds` of a quiet 440 Hz tone.
fn wav(seconds: u32, rate: u32) -> Vec<u8> {
    let frames = seconds * rate;
    let data_len = frames * 4;
    let mut v = Vec::with_capacity(44 + data_len as usize);
    v.extend_from_slice(b"RIFF");
    v.extend_from_slice(&(36 + data_len).to_le_bytes());
    v.extend_from_slice(b"WAVEfmt ");
    v.extend_from_slice(&16u32.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&2u16.to_le_bytes());
    v.extend_from_slice(&rate.to_le_bytes());
    v.extend_from_slice(&(rate * 4).to_le_bytes());
    v.extend_from_slice(&4u16.to_le_bytes());
    v.extend_from_slice(&16u16.to_le_bytes());
    v.extend_from_slice(b"data");
    v.extend_from_slice(&data_len.to_le_bytes());
    for i in 0..frames {
        let s = ((i as f32 * 440.0 * std::f32::consts::TAU / rate as f32).sin() * 3000.0) as i16;
        v.extend_from_slice(&s.to_le_bytes());
        v.extend_from_slice(&s.to_le_bytes());
    }
    v
}

/// Serves `body` as audio/wav at every path; returns the base URL.
fn media_server(body: Vec<u8>) -> String {
    let server = Arc::new(tiny_http::Server::http("127.0.0.1:0").unwrap());
    let port = server.server_addr().to_ip().unwrap().port();
    let body = Arc::new(body);
    thread::spawn(move || {
        for req in server.incoming_requests() {
            let r = tiny_http::Response::new(
                200.into(),
                vec![tiny_http::Header::from_bytes(&b"Content-Type"[..], &b"audio/wav"[..]).unwrap()],
                Cursor::new(body.as_ref().clone()),
                Some(body.len()),
                None,
            );
            let _ = req.respond(r);
        }
    });
    format!("http://127.0.0.1:{port}")
}

fn renderer(mode: NullMode) -> (Renderer, String, tempdir::Dir) {
    let dir = tempdir::Dir::new();
    let engine = Engine::start_null(NullOptions { mode, file: None }).unwrap();
    let r = Renderer::start(
        engine,
        Config {
            friendly_name: "Test Box".into(),
            udn: "uuid:00000000-0000-5000-8000-000000000001".into(),
            ip: Ipv4Addr::LOCALHOST,
            port: 0,
            cache: dir.path.clone(),
            ssdp: false,
            airplay: None,
            a2dp: false,
        },
    )
    .unwrap();
    let base = format!("http://127.0.0.1:{}", r.port());
    (r, base, dir)
}

mod tempdir {
    use std::path::PathBuf;
    pub struct Dir {
        pub path: PathBuf,
    }
    impl Dir {
        pub fn new() -> Dir {
            let path = std::env::temp_dir().join(format!("psalm-renderer-test-{}-{}", std::process::id(), uuid::Uuid::new_v4()));
            std::fs::create_dir_all(&path).unwrap();
            Dir { path }
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }
}

/// Sends an action; returns HTTP status and body.
fn soap(base: &str, service: &str, action: &str, args: &[(&str, &str)]) -> (u16, String) {
    let mut body = format!(
        "<?xml version=\"1.0\"?><s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\"><s:Body>\
         <u:{action} xmlns:u=\"urn:schemas-upnp-org:service:{service}:1\">"
    );
    for (k, v) in args {
        body.push_str(&format!("<{k}>{}</{k}>", psalm_renderer::soap::escape(v)));
    }
    body.push_str(&format!("</u:{action}></s:Body></s:Envelope>"));
    let agent: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).build().into();
    let mut r = agent
        .post(&format!("{base}/{service}/control"))
        .header("Content-Type", "text/xml; charset=\"utf-8\"")
        .header("SOAPACTION", &format!("\"urn:schemas-upnp-org:service:{service}:1#{action}\""))
        .send(body.as_bytes())
        .unwrap();
    (r.status().as_u16(), r.body_mut().read_to_string().unwrap())
}

fn value(body: &str, name: &str) -> String {
    let start = body.find(&format!("<{name}>")).map(|i| i + name.len() + 2);
    match start {
        Some(s) => psalm_renderer::soap::unescape(&body[s..s + body[s..].find(&format!("</{name}>")).unwrap()]),
        None => String::new(),
    }
}

fn state(base: &str) -> String {
    value(&soap(base, "AVTransport", "GetTransportInfo", &[("InstanceID", "0")]).1, "CurrentTransportState")
}

fn wait_state(base: &str, wanted: &str, within: Duration) -> bool {
    let end = Instant::now() + within;
    while Instant::now() < end {
        if state(base) == wanted {
            return true;
        }
        thread::sleep(Duration::from_millis(50));
    }
    false
}

#[test]
fn descriptions_are_served() {
    let (_r, base, _d) = renderer(NullMode::Accelerated);
    let d = ureq::get(&format!("{base}/description.xml")).call().unwrap().body_mut().read_to_string().unwrap();
    assert!(d.contains("<deviceType>urn:schemas-upnp-org:device:MediaRenderer:1</deviceType>"));
    assert!(d.contains("<friendlyName>Test Box</friendlyName>"));
    for s in ["AVTransport", "RenderingControl", "ConnectionManager"] {
        let x = ureq::get(&format!("{base}/{s}/scpd.xml")).call().unwrap().body_mut().read_to_string().unwrap();
        assert!(x.contains("<actionList>"), "{s}");
    }
}

#[test]
fn set_uri_play_pause_seek_stop() {
    let media = media_server(wav(20, 48_000));
    let (_r, base, _d) = renderer(NullMode::Realtime);
    assert_eq!(state(&base), "NO_MEDIA_PRESENT");
    assert_eq!(soap(&base, "AVTransport", "Play", &[("InstanceID", "0"), ("Speed", "1")]).0, 500, "nothing to play yet");

    let didl = "<DIDL-Lite><item><dc:title>Der Panther</dc:title><upnp:artist>Duo Camillo</upnp:artist></item></DIDL-Lite>";
    let uri = format!("{media}/panther.wav");
    let (status, _) = soap(&base, "AVTransport", "SetAVTransportURI", &[("InstanceID", "0"), ("CurrentURI", &uri), ("CurrentURIMetaData", didl)]);
    assert_eq!(status, 200);
    assert_eq!(state(&base), "STOPPED");
    let info = soap(&base, "AVTransport", "GetMediaInfo", &[("InstanceID", "0")]).1;
    assert_eq!(value(&info, "CurrentURI"), uri);
    assert_eq!(value(&info, "CurrentURIMetaData"), didl);

    assert_eq!(soap(&base, "AVTransport", "Play", &[("InstanceID", "0"), ("Speed", "1")]).0, 200);
    assert!(wait_state(&base, "PLAYING", Duration::from_secs(5)));
    thread::sleep(Duration::from_millis(1200));
    let pos = soap(&base, "AVTransport", "GetPositionInfo", &[("InstanceID", "0")]).1;
    assert_eq!(value(&pos, "TrackDuration"), "0:00:20");
    let rel = psalm_renderer::media::parse_time(&value(&pos, "RelTime")).unwrap();
    assert!(rel >= Duration::from_secs(1) && rel <= Duration::from_secs(3), "position {rel:?}");

    assert_eq!(soap(&base, "AVTransport", "Pause", &[("InstanceID", "0")]).0, 200);
    assert_eq!(state(&base), "PAUSED_PLAYBACK");
    assert_eq!(soap(&base, "AVTransport", "Seek", &[("InstanceID", "0"), ("Unit", "REL_TIME"), ("Target", "0:00:15")]).0, 200);
    thread::sleep(Duration::from_millis(300));
    let pos = soap(&base, "AVTransport", "GetPositionInfo", &[("InstanceID", "0")]).1;
    let rel = psalm_renderer::media::parse_time(&value(&pos, "RelTime")).unwrap();
    assert!(rel >= Duration::from_secs(15) && rel < Duration::from_secs(16), "after seek {rel:?}");
    assert_eq!(soap(&base, "AVTransport", "Seek", &[("InstanceID", "0"), ("Unit", "REL_TIME"), ("Target", "9:00:00")]).0, 500);
    assert_eq!(soap(&base, "AVTransport", "Seek", &[("InstanceID", "0"), ("Unit", "FRAME"), ("Target", "1")]).0, 500);

    // Play to the end: 5 s are left.
    assert_eq!(soap(&base, "AVTransport", "Play", &[("InstanceID", "0"), ("Speed", "1")]).0, 200);
    assert!(wait_state(&base, "STOPPED", Duration::from_secs(10)), "stops at the end");

    assert_eq!(soap(&base, "AVTransport", "Play", &[("InstanceID", "0"), ("Speed", "1")]).0, 200);
    assert!(wait_state(&base, "PLAYING", Duration::from_secs(5)));
    assert_eq!(soap(&base, "AVTransport", "Stop", &[("InstanceID", "0")]).0, 200);
    assert_eq!(state(&base), "STOPPED");
}

#[test]
fn next_uri_follows_without_gap() {
    let media = media_server(wav(2, 44_100));
    let (r, base, _d) = renderer(NullMode::Speedup(4));
    soap(&base, "AVTransport", "SetAVTransportURI", &[("InstanceID", "0"), ("CurrentURI", &format!("{media}/a.wav")), ("CurrentURIMetaData", "")]);
    soap(&base, "AVTransport", "SetNextAVTransportURI", &[("InstanceID", "0"), ("NextURI", &format!("{media}/b.wav")), ("NextURIMetaData", "")]);
    soap(&base, "AVTransport", "Play", &[("InstanceID", "0"), ("Speed", "1")]);
    let end = Instant::now() + Duration::from_secs(10);
    let mut moved = false;
    while Instant::now() < end {
        let info = soap(&base, "AVTransport", "GetMediaInfo", &[("InstanceID", "0")]).1;
        if value(&info, "CurrentURI").ends_with("/b.wav") && value(&info, "NextURI").is_empty() {
            moved = true;
            break;
        }
        thread::sleep(Duration::from_millis(50));
    }
    assert!(moved, "the renderer moved on to the next URI");
    assert_eq!(r.player.engine().track_generation(), 1);
    assert!(wait_state(&base, "STOPPED", Duration::from_secs(10)));
}

#[test]
fn volume_mute_and_protocols() {
    let (_r, base, _d) = renderer(NullMode::Accelerated);
    assert_eq!(soap(&base, "RenderingControl", "SetVolume", &[("InstanceID", "0"), ("Channel", "Master"), ("DesiredVolume", "35")]).0, 200);
    assert_eq!(value(&soap(&base, "RenderingControl", "GetVolume", &[("InstanceID", "0"), ("Channel", "Master")]).1, "CurrentVolume"), "35");
    assert_eq!(soap(&base, "RenderingControl", "SetVolume", &[("InstanceID", "0"), ("Channel", "Master"), ("DesiredVolume", "101")]).0, 500);
    assert_eq!(soap(&base, "RenderingControl", "SetMute", &[("InstanceID", "0"), ("Channel", "Master"), ("DesiredMute", "1")]).0, 200);
    assert_eq!(value(&soap(&base, "RenderingControl", "GetMute", &[("InstanceID", "0"), ("Channel", "Master")]).1, "CurrentMute"), "1");
    let sink = value(&soap(&base, "ConnectionManager", "GetProtocolInfo", &[]).1, "Sink");
    assert!(sink.contains("http-get:*:audio/mpeg:*") && sink.contains("http-get:*:audio/flac:*"));
    let (status, body) = soap(&base, "AVTransport", "GetTransportInfo", &[("InstanceID", "7")]);
    assert_eq!(status, 500);
    assert!(body.contains("<errorCode>718</errorCode>"));
    assert!(soap(&base, "AVTransport", "Dance", &[("InstanceID", "0")]).1.contains("<errorCode>401</errorCode>"));
}

#[test]
fn a_failed_fetch_stops_with_error() {
    let (_r, base, _d) = renderer(NullMode::Accelerated);
    soap(&base, "AVTransport", "SetAVTransportURI", &[("InstanceID", "0"), ("CurrentURI", "http://127.0.0.1:9/nothing.mp3"), ("CurrentURIMetaData", "")]);
    soap(&base, "AVTransport", "Play", &[("InstanceID", "0"), ("Speed", "1")]);
    let end = Instant::now() + Duration::from_secs(15);
    let mut status = String::new();
    while Instant::now() < end {
        status = value(&soap(&base, "AVTransport", "GetTransportInfo", &[("InstanceID", "0")]).1, "CurrentTransportStatus");
        if status == "ERROR_OCCURRED" {
            break;
        }
        thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(status, "ERROR_OCCURRED");
    assert_eq!(state(&base), "STOPPED");
}

#[test]
fn udn_file_is_made_once_and_kept() {
    let dir = tempdir::Dir::new();
    let path = dir.path.join("persist/renderer-udn");
    let first = psalm_renderer::udn_from_file(&path).unwrap();
    assert!(first.starts_with("uuid:") && first.len() == 41, "{first}");
    assert_eq!(psalm_renderer::udn_from_file(&path).unwrap(), first);
    std::fs::write(&path, "garbage").unwrap();
    assert_ne!(psalm_renderer::udn_from_file(&path).unwrap(), first, "a broken file is replaced");
}
