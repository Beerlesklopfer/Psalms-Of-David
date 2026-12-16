// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! An AirPlay 1 (RAOP) receiver: iPhones, iPads and Macs play on the box from the AirPlay menu, with no app.
//!
//! - mDNS announces `<device id>@<name>._raop._tcp`.
//! - RTSP over TCP: OPTIONS (with the `Apple-Challenge`), ANNOUNCE (codec and the wrapped AES key), SETUP (three UDP
//!   ports), RECORD, SET_PARAMETER (volume), FLUSH (pause, skip), TEARDOWN.
//! - The audio comes as RTP over UDP: decrypted, decoded (ALAC or L16), put in order by the jitter buffer (missing
//!   packets are asked for again on the control port), and pushed as a live 16-bit PCM stream into the same engine the
//!   UPnP renderer uses. The volume is shared: AirPlay and UPnP set the same one.
//!
//! The sender's clock is not followed: the engine plays what arrives at its own pace after its buffer, which is about
//! the two seconds of latency a sender expects. Good for music, not for lip sync with video.

pub mod crypto;
pub mod stream;

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::player::Player;
use stream::{CHANNELS, Decoder, Jitter, Out, RATE, StreamInfo, Unwrap};

pub const SERVICE_TYPE: &str = "_raop._tcp.local.";
/// Packets that may wait behind a missing one before it is given up (about 0.4 s).
const PATIENCE: usize = 50;

pub struct Config {
    pub name: String,
    pub ip: Ipv4Addr,
    /// RTSP port; 0 picks a free one.
    pub port: u16,
    /// The six bytes before the `@` of the service name; also part of the challenge response.
    pub device_id: [u8; 6],
    /// Announce over mDNS (off in tests).
    pub mdns: bool,
}

/// A device id from the renderer's UDN: stable as long as the UDN is, a locally administered unicast MAC.
pub fn device_id_from_udn(udn: &str) -> [u8; 6] {
    let id = uuid::Uuid::parse_str(udn.trim_start_matches("uuid:")).map(|u| *u.as_bytes()).unwrap_or([0x42; 16]);
    let mut d = [0u8; 6];
    d.copy_from_slice(&id[10..16]);
    d[0] = (d[0] | 0x02) & 0xfe;
    d
}

pub struct AirPlay {
    pub port: u16,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    mdns: Option<mdns_sd::ServiceDaemon>,
}

impl AirPlay {
    pub fn start(player: Arc<Player>, config: Config) -> io::Result<AirPlay> {
        let listener = TcpListener::bind(SocketAddr::from((Ipv4Addr::UNSPECIFIED, config.port)))?;
        listener.set_nonblocking(true)?;
        let port = listener.local_addr()?.port();
        let stop = Arc::new(AtomicBool::new(false));
        let shared = Arc::new(Shared { player, device_id: config.device_id, current: Mutex::new(None) });
        let thread = {
            let stop = stop.clone();
            thread::Builder::new().name("airplay-rtsp".into()).spawn(move || {
                while !stop.load(Ordering::Acquire) {
                    match listener.accept() {
                        Ok((conn, peer)) => {
                            let shared = shared.clone();
                            let _ = thread::Builder::new().name("airplay-conn".into()).spawn(move || {
                                if let Err(e) = serve(conn, &shared) {
                                    eprintln!("psalm-renderer: AirPlay {peer}: {e}");
                                }
                            });
                        }
                        Err(e) if e.kind() == io::ErrorKind::WouldBlock => thread::sleep(Duration::from_millis(100)),
                        Err(e) => {
                            eprintln!("psalm-renderer: AirPlay: {e}");
                            thread::sleep(Duration::from_millis(500));
                        }
                    }
                }
                if let Some(s) = shared.current.lock().unwrap_or_else(|e| e.into_inner()).take() {
                    s.end();
                }
            })?
        };
        let mdns = if config.mdns { Some(announce(&config, port).map_err(io::Error::other)?) } else { None };
        Ok(AirPlay { port, stop, thread: Some(thread), mdns })
    }
}

impl Drop for AirPlay {
    fn drop(&mut self) {
        if let Some(m) = self.mdns.take()
            && let Ok(rx) = m.shutdown()
        {
            let _ = rx.recv_timeout(Duration::from_secs(1));
        }
        self.stop.store(true, Ordering::Release);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn announce(config: &Config, port: u16) -> Result<mdns_sd::ServiceDaemon, mdns_sd::Error> {
    let daemon = mdns_sd::ServiceDaemon::new()?;
    let id: String = config.device_id.iter().map(|b| format!("{b:02X}")).collect();
    let host = std::fs::read_to_string("/etc/hostname").map(|h| h.trim().split('.').next().unwrap_or("").to_owned()).ok().filter(|h| !h.is_empty());
    let host = format!("{}.local.", host.unwrap_or_else(|| format!("psalm-{}", id.to_lowercase())));
    let txt: &[(&str, &str)] = &[
        ("txtvers", "1"),
        ("ch", "2"),
        ("cn", "0,1"),
        ("et", "0,1"),
        ("ek", "1"),
        ("sv", "false"),
        ("da", "true"),
        ("sr", "44100"),
        ("ss", "16"),
        ("pw", "false"),
        ("vn", "65537"),
        ("tp", "UDP"),
        ("vs", "130.14"),
        ("am", "PsalmRenderer"),
        ("sf", "0x4"),
    ];
    let info = mdns_sd::ServiceInfo::new(
        SERVICE_TYPE,
        &format!("{id}@{}", config.name),
        &host,
        IpAddr::V4(config.ip),
        port,
        txt,
    )?;
    daemon.register(info)?;
    Ok(daemon)
}

struct Shared {
    player: Arc<Player>,
    device_id: [u8; 6],
    /// The session that plays; a new one ends it (the last sender wins).
    current: Mutex<Option<Arc<Session>>>,
}

/// One RTSP request.
struct Request {
    method: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Request {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }
}

fn read_request(reader: &mut BufReader<TcpStream>) -> io::Result<Option<Request>> {
    let mut line = String::new();
    if reader.read_line(&mut line)? == 0 {
        return Ok(None);
    }
    let method = line.split_whitespace().next().unwrap_or("").to_owned();
    let mut headers = Vec::new();
    loop {
        line.clear();
        if reader.read_line(&mut line)? == 0 {
            return Ok(None);
        }
        let l = line.trim_end();
        if l.is_empty() {
            break;
        }
        if let Some((k, v)) = l.split_once(':') {
            headers.push((k.trim().to_owned(), v.trim().to_owned()));
        }
    }
    let mut req = Request { method, headers, body: Vec::new() };
    let len: usize = req.header("Content-Length").and_then(|v| v.parse().ok()).unwrap_or(0);
    if len > 1 << 20 {
        return Err(io::Error::other("request body too large"));
    }
    req.body.resize(len, 0);
    reader.read_exact(&mut req.body)?;
    Ok(Some(req))
}

fn serve(conn: TcpStream, shared: &Shared) -> io::Result<()> {
    conn.set_read_timeout(Some(Duration::from_secs(600)))?;
    let local = conn.local_addr()?.ip();
    let peer = conn.peer_addr()?.ip();
    let mut writer = conn.try_clone()?;
    let mut reader = BufReader::new(conn);
    // What this connection announced and set up.
    let mut info: Option<StreamInfo> = None;
    let mut mine: Option<Arc<Session>> = None;
    while let Some(req) = read_request(&mut reader)? {
        let mut status = "200 OK";
        let mut extra: Vec<(String, String)> = Vec::new();
        let mut body = String::new();
        if let Some(challenge) = req.header("Apple-Challenge")
            && let Some(response) = crypto::apple_response(challenge, local, &shared.device_id)
        {
            extra.push(("Apple-Response".into(), response));
        }
        match req.method.as_str() {
            "OPTIONS" => extra.push((
                "Public".into(),
                "ANNOUNCE, SETUP, RECORD, PAUSE, FLUSH, TEARDOWN, OPTIONS, GET_PARAMETER, SET_PARAMETER".into(),
            )),
            "ANNOUNCE" => match stream::parse_announce(&String::from_utf8_lossy(&req.body)) {
                Ok(i) => info = Some(i),
                Err(e) => {
                    eprintln!("psalm-renderer: AirPlay ANNOUNCE: {e}");
                    status = "415 Unsupported Media Type";
                }
            },
            "SETUP" => {
                let control_port = req
                    .header("Transport")
                    .and_then(|t| t.split(';').find_map(|p| p.trim().strip_prefix("control_port=")))
                    .and_then(|p| p.parse::<u16>().ok());
                match (&info, control_port) {
                    (Some(i), Some(cport)) => {
                        let session = Session::start(shared.player.clone(), i.clone(), SocketAddr::new(peer, cport))?;
                        extra.push((
                            "Transport".into(),
                            format!(
                                "RTP/AVP/UDP;unicast;interleaved=0-1;mode=record;control_port={};timing_port={};server_port={}",
                                session.control_port, session.timing_port, session.audio_port
                            ),
                        ));
                        extra.push(("Session".into(), "1".into()));
                        let old = shared.current.lock().unwrap_or_else(|e| e.into_inner()).replace(session.clone());
                        if let Some(old) = old {
                            old.end();
                        }
                        if let Some(m) = mine.replace(session) {
                            m.end();
                        }
                    }
                    _ => status = "455 Method Not Valid In This State",
                }
            }
            "RECORD" => extra.push(("Audio-Latency".into(), "11025".into())),
            "FLUSH" => {
                if let Some(s) = &mine {
                    s.flush.store(true, Ordering::Release);
                }
            }
            "SET_PARAMETER" => {
                let text = String::from_utf8_lossy(&req.body);
                if let Some(v) = text.lines().find_map(|l| l.trim().strip_prefix("volume:"))
                    && let Ok(db) = v.trim().parse::<f32>()
                {
                    shared.player.set_volume(volume_percent(db));
                }
            }
            "GET_PARAMETER" => {
                if String::from_utf8_lossy(&req.body).contains("volume") {
                    body = format!("volume: {:.6}\r\n", volume_db(shared.player.volume()));
                    extra.push(("Content-Type".into(), "text/parameters".into()));
                }
            }
            "TEARDOWN" => {
                if let Some(s) = mine.take() {
                    s.end();
                }
                extra.push(("Connection".into(), "close".into()));
            }
            "PAUSE" => {}
            _ => status = "501 Not Implemented",
        }
        let mut out = format!(
            "RTSP/1.0 {status}\r\nCSeq: {}\r\nServer: AirTunes/105.1\r\nAudio-Jack-Status: connected; type=analog\r\n",
            req.header("CSeq").unwrap_or("0")
        );
        for (k, v) in &extra {
            out.push_str(&format!("{k}: {v}\r\n"));
        }
        out.push_str(&format!("Content-Length: {}\r\n\r\n{body}", body.len()));
        writer.write_all(out.as_bytes())?;
        if req.method == "TEARDOWN" {
            break;
        }
    }
    if let Some(s) = mine {
        s.end();
    }
    Ok(())
}

/// AirPlay volume (dB, -30 .. 0, -144 for mute) as the renderer's percent: the amplitude factor.
pub fn volume_percent(db: f32) -> u8 {
    if db <= -100.0 { 0 } else { (10f32.powf(db.clamp(-30.0, 0.0) / 20.0) * 100.0).round().clamp(0.0, 100.0) as u8 }
}

pub fn volume_db(percent: u8) -> f32 {
    if percent == 0 { -144.0 } else { (20.0 * (f32::from(percent) / 100.0).log10()).clamp(-30.0, 0.0) }
}

/// The UDP side of one SETUP and the thread that plays what arrives.
struct Session {
    audio_port: u16,
    control_port: u16,
    timing_port: u16,
    stop: AtomicBool,
    flush: AtomicBool,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl Session {
    fn start(player: Arc<Player>, info: StreamInfo, client_control: SocketAddr) -> io::Result<Arc<Session>> {
        let audio = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
        let control = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
        let timing = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
        audio.set_read_timeout(Some(Duration::from_millis(20)))?;
        control.set_nonblocking(true)?;
        let session = Arc::new(Session {
            audio_port: audio.local_addr()?.port(),
            control_port: control.local_addr()?.port(),
            timing_port: timing.local_addr()?.port(),
            stop: AtomicBool::new(false),
            flush: AtomicBool::new(false),
            thread: Mutex::new(None),
        });
        let decoder = Decoder::new(&info).map_err(io::Error::other)?;
        let me = session.clone();
        let t = thread::Builder::new().name("airplay-audio".into()).spawn(move || {
            let _timing = timing;
            Receiver {
                player,
                info,
                decoder,
                jitter: Jitter::new(PATIENCE),
                unwrap: Unwrap::default(),
                epoch: None,
                lost_owner: false,
            }
            .run(&me, &audio, &control, client_control);
        })?;
        *session.thread.lock().unwrap_or_else(|e| e.into_inner()) = Some(t);
        Ok(session)
    }

    fn end(&self) {
        self.stop.store(true, Ordering::Release);
        let t = self.thread.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(t) = t
            && t.thread().id() != thread::current().id()
        {
            let _ = t.join();
        }
    }
}

struct Receiver {
    player: Arc<Player>,
    info: StreamInfo,
    decoder: Decoder,
    jitter: Jitter,
    unwrap: Unwrap,
    /// The engine is ours (we started a stream with this owner value).
    epoch: Option<u64>,
    /// UPnP took the engine back: drop the audio until the sender flushes or starts again.
    lost_owner: bool,
}

impl Receiver {
    fn run(&mut self, session: &Session, audio: &UdpSocket, control: &UdpSocket, client_control: SocketAddr) {
        let mut buf = [0u8; 2048];
        let mut samples = Vec::with_capacity(self.info.frames_per_packet as usize * 2);
        while !session.stop.load(Ordering::Acquire) {
            if session.flush.swap(false, Ordering::AcqRel) {
                self.stop_stream();
                self.jitter.reset();
                self.unwrap = Unwrap::default();
                self.lost_owner = false;
            }
            // Resent packets arrive on the control port.
            while let Ok(n) = control.recv(&mut buf) {
                if n > 4 && buf[1] & 0x7f == 0x56 {
                    self.packet(&buf[4..n], &mut samples);
                }
            }
            match audio.recv(&mut buf) {
                Ok(n) if n > 12 && buf[1] & 0x7f == 0x60 => self.packet(&buf[..n], &mut samples),
                _ => {}
            }
            if let Some((first, count)) = self.jitter.missing() {
                let mut req = [0x80u8, 0xd5, 0, 1, 0, 0, 0, 0];
                req[4..6].copy_from_slice(&(first as u16).to_be_bytes());
                req[6..8].copy_from_slice(&(count.min(0xffff) as u16).to_be_bytes());
                let _ = control.send_to(&req, client_control);
            }
            while let Some(out) = self.jitter.take() {
                match out {
                    Out::Audio(s) => self.push(&s, session),
                    Out::Lost => {
                        let silence = vec![0i16; self.info.frames_per_packet as usize * usize::from(CHANNELS)];
                        self.push(&silence, session);
                    }
                }
            }
        }
        if let Some(epoch) = self.epoch.take()
            && self.player.owns(epoch)
        {
            let _ = self.player.engine().stream_end();
        }
    }

    /// One RTP packet (12-byte header, then the payload).
    fn packet(&mut self, p: &[u8], samples: &mut Vec<i16>) {
        if p.len() <= 12 {
            return;
        }
        let seq = u16::from_be_bytes([p[2], p[3]]);
        samples.clear();
        if self.decoder.decode(&p[12..], samples) {
            let seq = self.unwrap.extend(seq);
            self.jitter.put(seq, std::mem::take(samples));
        }
    }

    fn stop_stream(&mut self) {
        if let Some(epoch) = self.epoch.take()
            && self.player.owns(epoch)
        {
            self.player.engine().stop();
        }
    }

    fn push(&mut self, samples: &[i16], session: &Session) {
        if self.lost_owner {
            return;
        }
        let engine = self.player.engine();
        let epoch = match self.epoch {
            Some(e) if self.player.owns(e) => e,
            Some(_) => {
                self.epoch = None;
                self.lost_owner = true;
                return;
            }
            None => {
                let e = self.player.take_over();
                if engine.load_stream(true, "AirPlay").is_err() {
                    return;
                }
                self.epoch = Some(e);
                write_all(engine, &wav_header(), session);
                e
            }
        };
        let _ = epoch;
        let mut bytes = Vec::with_capacity(samples.len() * 2);
        for s in samples {
            bytes.extend_from_slice(&s.to_le_bytes());
        }
        write_all(engine, &bytes, session);
    }
}

/// Pushes all of `data`, waiting while the engine's queue is full.
fn write_all(engine: &psalm_audio::Engine, mut data: &[u8], session: &Session) {
    while !data.is_empty() && !session.stop.load(Ordering::Acquire) && !session.flush.load(Ordering::Acquire) {
        match engine.stream_push(data) {
            Ok(0) => thread::sleep(Duration::from_millis(5)),
            Ok(n) => data = &data[n..],
            Err(_) => return,
        }
    }
}

/// A WAV header for 16-bit stereo at 44.1 kHz whose sizes are left open: the engine reads it as a live stream.
fn wav_header() -> Vec<u8> {
    let mut h = Vec::with_capacity(44);
    h.extend_from_slice(b"RIFF");
    h.extend_from_slice(&u32::MAX.to_le_bytes());
    h.extend_from_slice(b"WAVEfmt ");
    h.extend_from_slice(&16u32.to_le_bytes());
    h.extend_from_slice(&1u16.to_le_bytes());
    h.extend_from_slice(&CHANNELS.to_le_bytes());
    h.extend_from_slice(&RATE.to_le_bytes());
    h.extend_from_slice(&(RATE * 4).to_le_bytes());
    h.extend_from_slice(&4u16.to_le_bytes());
    h.extend_from_slice(&16u16.to_le_bytes());
    h.extend_from_slice(b"data");
    h.extend_from_slice(&(u32::MAX - 36).to_le_bytes());
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volumes() {
        assert_eq!(volume_percent(0.0), 100);
        assert_eq!(volume_percent(-6.0), 50);
        assert_eq!(volume_percent(-30.0), 3);
        assert_eq!(volume_percent(-144.0), 0);
        assert_eq!(volume_db(0), -144.0);
        assert!((volume_db(50) + 6.02).abs() < 0.01);
    }

    /// A sender as an iPad is one: RTSP with the challenge, ANNOUNCE with ALAC and a wrapped key, SETUP, RECORD, then
    /// encrypted ALAC packets over UDP. One packet is held back: the receiver must ask for it on the control port and
    /// play it in its place. Everything sent must come out of the engine, in order.
    #[test]
    fn an_airplay_sender_plays_through_to_the_engine() {
        use base64::Engine as _;
        use psalm_audio::{Engine, NullMode, NullOptions, State};
        use rsa::Pkcs1v15Sign;
        use std::io::{BufRead, BufReader, Read, Write};

        let dir = std::env::temp_dir().join(format!("airplay-test-{}", uuid::Uuid::new_v4()));
        let engine = Engine::start_null(NullOptions { mode: NullMode::Accelerated, file: None }).unwrap();
        let capture = engine.null_capture().unwrap();
        let player = Player::new(engine, &dir).unwrap();
        let device_id = [0x02, 1, 2, 3, 4, 5];
        let airplay = AirPlay::start(
            player.clone(),
            Config { name: "Test".into(), ip: Ipv4Addr::LOCALHOST, port: 0, device_id, mdns: false },
        )
        .unwrap();

        let conn = TcpStream::connect((Ipv4Addr::LOCALHOST, airplay.port)).unwrap();
        conn.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let mut w = conn.try_clone().unwrap();
        let mut r = BufReader::new(conn);
        let mut cseq = 0;
        let mut rtsp = |method: &str, headers: &str, body: &str| -> Vec<(String, String)> {
            cseq += 1;
            write!(
                w,
                "{method} rtsp://127.0.0.1/1 RTSP/1.0\r\nCSeq: {cseq}\r\n{headers}Content-Length: {}\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
            let mut line = String::new();
            r.read_line(&mut line).unwrap();
            assert!(line.starts_with("RTSP/1.0 200"), "{method}: {line}");
            let mut headers = Vec::new();
            loop {
                line.clear();
                r.read_line(&mut line).unwrap();
                match line.trim_end().split_once(':') {
                    Some((k, v)) => headers.push((k.to_owned(), v.trim().to_owned())),
                    None => break,
                }
            }
            let len: usize = headers.iter().find(|(k, _)| k == "Content-Length").map_or(0, |(_, v)| v.parse().unwrap());
            let mut body = vec![0; len];
            r.read_exact(&mut body).unwrap();
            headers
        };
        let get = |h: &[(String, String)], k: &str| h.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone()).unwrap();

        // The challenge: the answer must verify with the AirPort Express public key.
        let challenge = [0x5au8; 16];
        let h = rtsp(
            "OPTIONS",
            &format!("Apple-Challenge: {}\r\n", base64::engine::general_purpose::STANDARD_NO_PAD.encode(challenge)),
            "",
        );
        let signature = crypto::base64_decode(&get(&h, "Apple-Response")).unwrap();
        let mut signed = challenge.to_vec();
        signed.extend_from_slice(&[127, 0, 0, 1]);
        signed.extend_from_slice(&device_id);
        signed.resize(32, 0);
        crypto::tests::public().verify(Pkcs1v15Sign::new_unprefixed(), &signed, &signature).unwrap();

        let (aes, iv) = (*b"k3y-for-a1rplay!", [0x11u8; 16]);
        rtsp("ANNOUNCE", "Content-Type: application/sdp\r\n", &stream::tests::announce(&aes, &iv));
        let my_control = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        my_control.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        let h = rtsp(
            "SETUP",
            &format!(
                "Transport: RTP/AVP/UDP;unicast;interleaved=0-1;mode=record;control_port={};timing_port=6002\r\n",
                my_control.local_addr().unwrap().port()
            ),
            "",
        );
        let transport = get(&h, "Transport");
        let port_of = |name: &str| -> u16 {
            transport.split(';').find_map(|p| p.strip_prefix(&format!("{name}="))).unwrap().parse().unwrap()
        };
        let (server_audio, server_control) = (port_of("server_port"), port_of("control_port"));
        rtsp("RECORD", "Range: npt=0-\r\nRTP-Info: seq=100;rtptime=0\r\n", "");
        rtsp("SET_PARAMETER", "Content-Type: text/parameters\r\n", "volume: -6.0\r\n");
        assert_eq!(player.volume(), 50);

        let audio = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let packet = |seq: u16| -> (Vec<u8>, Vec<i16>) {
            let samples: Vec<i16> = (0..352 * 2).map(|i| ((seq as i32 * 1000 + i) % 30000) as i16).collect();
            let mut payload = stream::tests::alac_escape_frame(&samples);
            crypto::tests::encrypt(&aes, &iv, &mut payload);
            let mut p = vec![0x80, 0x60];
            p.extend_from_slice(&seq.to_be_bytes());
            p.extend_from_slice(&(u32::from(seq) * 352).to_be_bytes());
            p.extend_from_slice(&[0, 0, 0, 1]);
            p.extend_from_slice(&payload);
            (p, samples)
        };
        let mut expected = Vec::new();
        for seq in 100u16..140 {
            let (p, samples) = packet(seq);
            expected.extend_from_slice(&samples);
            if seq != 110 {
                audio.send_to(&p, (Ipv4Addr::LOCALHOST, server_audio)).unwrap();
            }
            thread::sleep(Duration::from_millis(2));
        }
        // The receiver asks for 110 again.
        let mut req = [0u8; 64];
        let (n, from) = my_control.recv_from(&mut req).unwrap();
        assert_eq!(&req[..2], &[0x80, 0xd5]);
        assert_eq!(n, 8);
        assert_eq!(u16::from_be_bytes([req[4], req[5]]), 110);
        assert_eq!(u16::from_be_bytes([req[6], req[7]]), 1);
        assert_eq!(from.port(), server_control);
        let mut resent = vec![0x80, 0xd6, 0, 1];
        resent.extend_from_slice(&packet(110).0);
        my_control.send_to(&resent, (Ipv4Addr::LOCALHOST, server_control)).unwrap();
        thread::sleep(Duration::from_millis(300));

        rtsp("TEARDOWN", "", "");
        let e = player.engine();
        let end = std::time::Instant::now() + Duration::from_secs(10);
        while e.state() != State::Ended && std::time::Instant::now() < end {
            thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(e.state(), State::Ended, "{:?}", e.error());
        let played = capture.samples();
        assert_eq!(played.len(), expected.len(), "every packet, the resent one too");
        for (i, (a, b)) in played.iter().zip(&expected).enumerate() {
            assert!((a * 32768.0 - f32::from(*b)).abs() < 1.0, "sample {i}: {a} vs {b}");
        }
        drop(airplay);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn device_ids_are_stable_local_unicast_macs() {
        let a = device_id_from_udn("uuid:1e50a4da-169d-4299-b6b3-e58d0813bd32");
        assert_eq!(a, device_id_from_udn("uuid:1e50a4da-169d-4299-b6b3-e58d0813bd32"));
        assert_eq!(a[0] & 0x03, 0x02);
    }
}
