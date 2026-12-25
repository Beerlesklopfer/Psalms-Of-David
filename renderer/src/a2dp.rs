// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Bluetooth: phones pair with the renderer as with a speaker (A2DP sink, SBC) and play on it, with no app.
//!
//! BlueZ does the Bluetooth (pairing, AVDTP, AVRCP); this module is the sink endpoint on its D-Bus API and the adapter
//! to the player, like [`crate::airplay`]:
//!
//! - At start the adapter is powered. Whether it is discoverable and pairable is left to BlueZ and the device (its
//!   `main.conf`, a desktop's settings, a pairing button). An agent with the capability `NoInputNoOutput` lets phones pair without a PIN (Just Works) and authorizes the audio services (A2DP, AVRCP) of
//!   every connection; nothing else (no HID, no network), and no device is marked trusted.
//! - An `org.bluez.MediaEndpoint1` for the A2DP sink with SBC (44.1/48 kHz, every channel mode, bitpool up to 53) is
//!   registered. When the phone starts the stream, the transport is acquired; its socket delivers RTP packets of SBC
//!   frames, decoded by [`bt_classic_sbc`] and fed as a [`LiveStream`] into the engine. Pause on the phone suspends the
//!   transport and ends the stream; UPnP and AirPlay take the engine over as from each other.
//! - The phone's volume (AVRCP absolute volume, the transport's `Volume` 0–127) sets the player volume in software.
//! - bluetoothd may start later or restart: the service retries every 5 seconds and registers again.

use std::collections::HashMap;
use std::io::{ErrorKind, Read};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use bt_classic_sbc::{BitpoolPolicy, CAPABILITY_LEN, Capabilities, Decoder, MAX_PCM_SAMPLES, Preferences};
use bt_classic_sbc::{MAX_BITPOOL, MIN_BITPOOL, SamplingFrequency};
use dbus::arg::{PropMap, RefArg, Variant};
use dbus::blocking::Connection;
use dbus::blocking::stdintf::org_freedesktop_dbus::{ObjectManager, Properties, PropertiesPropertiesChanged};
use dbus::channel::MatchingReceiver;
use dbus::message::{MatchRule, SignalArgs};
use dbus::{MethodErr, Path};
use dbus_crossroads::Crossroads;

use crate::live::LiveStream;
use crate::player::Player;

/// The A2DP sink service class.
pub const A2DP_SINK_UUID: &str = "0000110b-0000-1000-8000-00805f9b34fb";
/// Services the agent lets a phone use: A2DP (source, sink, the profile), AVRCP (remote, target, controller),
/// AVDTP and AVCTP.
const AUDIO_SERVICES: [u16; 8] = [0x110a, 0x110b, 0x110d, 0x110c, 0x110e, 0x110f, 0x0019, 0x0017];
const CODEC_SBC: u8 = 0x00;
/// Our SBC capabilities in BlueZ's form (without media and codec type): 44.1 and 48 kHz, all channel modes, all block
/// lengths, 4 and 8 subbands, both allocation methods, bitpool 2–53.
pub const SBC_CAPABILITIES: [u8; 4] = [0x30 | 0x0f, 0xff, MIN_BITPOOL, MAX_BITPOOL];

const BLUEZ: &str = "org.bluez";
const AGENT_PATH: &str = "/org/psalms/renderer/agent";
const ENDPOINT_PATH: &str = "/org/psalms/renderer/a2dp_sink_sbc";
const TIMEOUT: Duration = Duration::from_secs(10);
/// Packets the queue between the socket and the engine holds (a packet is 10–40 ms of audio).
const QUEUE: usize = 150;

/// The configuration we choose from a phone's SBC capabilities (BlueZ's 4-byte form), or `None` if nothing fits.
/// Prefers 48 kHz (the box's DAC rate), joint stereo, 16 blocks, 8 subbands, loudness, the highest common bitpool.
pub fn select_configuration(capabilities: &[u8]) -> Option<[u8; 4]> {
    let &[modes, blocks, min, max] = capabilities else { return None };
    // A phone may offer bitpools beyond what an SBC sink must support; we take the common range.
    let theirs =
        Capabilities::decode(&[0, CODEC_SBC, modes, blocks, min.max(MIN_BITPOOL), max.min(MAX_BITPOOL)]).ok()?;
    let ours = sbc_capabilities();
    let both = theirs.intersect(&ours).ok()?;
    let preferences = Preferences {
        frequency: SamplingFrequency::Hz48000,
        bitpool: BitpoolPolicy::Fixed(both.max_bitpool),
        ..Preferences::default()
    };
    let config = both.select(&preferences).ok()?;
    let mut chosen = Capabilities::from_config(config);
    chosen.min_bitpool = both.min_bitpool;
    let mut out = [0u8; CAPABILITY_LEN];
    chosen.encode(&mut out).ok()?;
    Some([out[2], out[3], out[4], out[5]])
}

fn sbc_capabilities() -> Capabilities {
    let c = SBC_CAPABILITIES;
    Capabilities::decode(&[0, CODEC_SBC, c[0], c[1], c[2], c[3]]).expect("valid SBC capabilities")
}

/// AVRCP absolute volume (0–127) as the renderer's percent (the amplitude factor), on a cubic curve as PipeWire does:
/// the phone's steps are evenly spaced in loudness, not in amplitude.
pub fn volume_percent(volume: u16) -> u8 {
    let v = f32::from(volume.min(127)) / 127.0;
    (v * v * v * 100.0).round() as u8
}

/// The payload of an RTP packet (version 2; CSRCs, a header extension and padding skipped).
pub fn rtp_payload(packet: &[u8]) -> Option<&[u8]> {
    if packet.len() < 12 || packet[0] >> 6 != 2 {
        return None;
    }
    let mut start = 12 + 4 * usize::from(packet[0] & 0x0f);
    if packet[0] & 0x10 != 0 {
        let ext = packet.get(start..start + 4)?;
        start += 4 + 4 * usize::from(u16::from_be_bytes([ext[2], ext[3]]));
    }
    let mut end = packet.len();
    if packet[0] & 0x20 != 0 {
        let pad = usize::from(*packet.last()?);
        if pad == 0 || pad > end.saturating_sub(start) {
            return None;
        }
        end -= pad;
    }
    packet.get(start..end)
}

/// The SBC media payload of an A2DP packet: its header octet and the frames.
#[derive(Debug, PartialEq, Eq)]
pub struct SbcPayload<'a> {
    /// The number of frames (or, for a fragment, the fragments still to come).
    pub frames: u8,
    /// A frame split over packets (only with a tiny MTU; not played).
    pub fragmented: bool,
    pub data: &'a [u8],
}

pub fn sbc_payload(payload: &[u8]) -> Option<SbcPayload<'_>> {
    let (&header, data) = payload.split_first()?;
    Some(SbcPayload { frames: header & 0x0f, fragmented: header & 0x80 != 0, data })
}

/// Decodes the packets of one stream and plays them as a live stream; the stream ends when this is dropped.
pub struct Sink {
    player: Arc<Player>,
    decoder: Decoder,
    /// The live stream and its format (rate, channels).
    stream: Option<(LiveStream, u32, u16)>,
}

impl Sink {
    pub fn new(player: Arc<Player>) -> Sink {
        Sink { player, decoder: Decoder::new(), stream: None }
    }

    /// One packet from the transport's socket. Broken packets and frames are skipped.
    pub fn packet(&mut self, packet: &[u8]) {
        let Some(payload) = rtp_payload(packet).and_then(sbc_payload) else { return };
        if payload.fragmented {
            return;
        }
        let mut data = payload.data;
        let mut out = [0i16; MAX_PCM_SAMPLES];
        let mut pcm = Vec::with_capacity(usize::from(payload.frames) * 512);
        for _ in 0..payload.frames {
            let Ok(frame) = self.decoder.decode(data, &mut out) else { break };
            let format = (frame.config.frequency.hertz(), frame.config.channels() as u16);
            if self.stream.as_ref().map(|(_, r, c)| (*r, *c)) != Some(format) {
                self.send(std::mem::take(&mut pcm));
                let stream = LiveStream::start(self.player.clone(), format.0, format.1, QUEUE, "Bluetooth");
                self.stream = Some((stream, format.0, format.1));
            }
            for s in &out[..frame.samples] {
                pcm.extend_from_slice(&s.to_le_bytes());
            }
            data = &data[frame.bytes_consumed.min(data.len())..];
        }
        self.send(pcm);
    }

    fn send(&self, pcm: Vec<u8>) {
        if let Some((stream, _, _)) = &self.stream
            && !pcm.is_empty()
        {
            stream.push(pcm);
        }
    }
}

/// The running Bluetooth sink; stops (and unregisters) when dropped.
pub struct A2dp {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl A2dp {
    /// Starts the service thread. It does not fail: without bluetoothd it waits for one.
    pub fn start(player: Arc<Player>) -> A2dp {
        let stop = Arc::new(AtomicBool::new(false));
        let thread = {
            let stop = stop.clone();
            thread::Builder::new().name("a2dp".into()).spawn(move || service(player, &stop)).ok()
        };
        A2dp { stop, thread }
    }
}

impl Drop for A2dp {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn service(player: Arc<Player>, stop: &AtomicBool) {
    let mut last = String::new();
    while !stop.load(Ordering::Acquire) {
        if let Err(e) = run(&player, stop)
            && e != last
        {
            eprintln!("psalm-renderer: Bluetooth: {e}; trying again every 5 s");
            last = e;
        }
        let end = Instant::now() + Duration::from_secs(5);
        while !stop.load(Ordering::Acquire) && Instant::now() < end {
            thread::sleep(Duration::from_millis(200));
        }
    }
}

/// What the D-Bus handlers leave for the service loop (they must not call BlueZ themselves).
enum Action {
    Acquire(Path<'static>),
    Release,
}

#[derive(Default)]
struct Shared {
    transport: Option<Path<'static>>,
    actions: Vec<Action>,
}

impl Shared {
    fn transport_state(&mut self, transport: &Path<'static>, props: &PropMap, player: &Player) {
        if self.transport.as_ref() != Some(transport) {
            return;
        }
        if let Some(state) = props.get("State").and_then(|v| v.0.as_str()) {
            match state {
                "pending" => self.actions.push(Action::Acquire(transport.clone())),
                "idle" => self.actions.push(Action::Release),
                _ => {}
            }
        }
        if let Some(volume) = props.get("Volume").and_then(|v| v.0.as_u64()) {
            player.set_volume(volume_percent(volume.min(127) as u16));
        }
    }
}

/// The socket reader of an acquired transport.
struct Reader {
    stop: Arc<AtomicBool>,
    thread: JoinHandle<()>,
}

impl Reader {
    fn start(fd: std::os::fd::OwnedFd, mtu: u16, player: Arc<Player>) -> std::io::Result<Reader> {
        let socket = socket2::Socket::from(fd);
        // BlueZ hands the fd over non-blocking: a read would return at once and spin. Blocking with a timeout, the
        // thread sleeps until a packet comes and still sees `stop` within 200 ms.
        socket.set_nonblocking(false)?;
        socket.set_read_timeout(Some(Duration::from_millis(200)))?;
        let stop = Arc::new(AtomicBool::new(false));
        let thread = {
            let stop = stop.clone();
            thread::Builder::new().name("a2dp-reader".into()).spawn(move || {
                let mut sink = Sink::new(player);
                let mut buf = vec![0u8; usize::from(mtu).max(1024)];
                while !stop.load(Ordering::Acquire) {
                    match (&socket).read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => sink.packet(&buf[..n]),
                        Err(e)
                            if matches!(
                                e.kind(),
                                ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
                            ) => {}
                        Err(_) => break,
                    }
                }
            })?
        };
        Ok(Reader { stop, thread })
    }

    fn stop(self) {
        self.stop.store(true, Ordering::Release);
        let _ = self.thread.join();
    }
}

fn err(context: &str) -> impl Fn(dbus::Error) -> String + '_ {
    move |e| format!("{context}: {}", e.message().unwrap_or("D-Bus error"))
}

/// One life of bluetoothd: set the adapter up, register, serve until `stop` or bluetoothd goes away.
fn run(player: &Arc<Player>, stop: &AtomicBool) -> Result<(), String> {
    let conn = Connection::new_system().map_err(err("system bus"))?;
    let owner = bluez_owner(&conn)?;
    let adapter = find_adapter(&conn)?;

    let shared = Arc::new(Mutex::new(Shared::default()));
    let mut cr = Crossroads::new();
    let agent = cr.register("org.bluez.Agent1", |b| {
        b.method("Release", (), (), |_, _: &mut (), (): ()| Ok(()));
        b.method("RequestPinCode", ("device",), ("pincode",), |_, _: &mut (), (_,): (Path,)| Ok(("0000".to_owned(),)));
        b.method("DisplayPinCode", ("device", "pincode"), (), |_, _: &mut (), (_, _): (Path, String)| Ok(()));
        b.method("RequestPasskey", ("device",), ("passkey",), |_, _: &mut (), (_,): (Path,)| Ok((0u32,)));
        b.method(
            "DisplayPasskey",
            ("device", "passkey", "entered"),
            (),
            |_, _: &mut (), (_, _, _): (Path, u32, u16)| Ok(()),
        );
        b.method("RequestConfirmation", ("device", "passkey"), (), |_, _: &mut (), (_, _): (Path, u32)| Ok(()));
        b.method("RequestAuthorization", ("device",), (), |_, _: &mut (), (_,): (Path,)| Ok(()));
        b.method("AuthorizeService", ("device", "uuid"), (), |_, _: &mut (), (_, uuid): (Path, String)| {
            if is_audio_service(&uuid) {
                Ok(())
            } else {
                Err(MethodErr::from(("org.bluez.Error.Rejected", "only audio")))
            }
        });
        b.method("Cancel", (), (), |_, _: &mut (), (): ()| Ok(()));
    });
    let endpoint = {
        let (set, clear, release) = (shared.clone(), shared.clone(), shared.clone());
        let player = player.clone();
        cr.register("org.bluez.MediaEndpoint1", move |b| {
            b.method(
                "SetConfiguration",
                ("transport", "properties"),
                (),
                move |_, _: &mut (), (transport, props): (Path<'static>, PropMap)| {
                    let mut s = set.lock().unwrap_or_else(|e| e.into_inner());
                    if s.transport.as_ref() != Some(&transport) {
                        s.actions.push(Action::Release);
                    }
                    s.transport = Some(transport.clone());
                    s.transport_state(&transport, &props, &player);
                    Ok(())
                },
            );
            b.method(
                "SelectConfiguration",
                ("capabilities",),
                ("configuration",),
                |_, _: &mut (), (caps,): (Vec<u8>,)| {
                    select_configuration(&caps).map(|c| (c.to_vec(),)).ok_or_else(|| {
                        MethodErr::from(("org.bluez.Error.InvalidArguments", "no common SBC configuration"))
                    })
                },
            );
            b.method("ClearConfiguration", ("transport",), (), move |_, _: &mut (), (transport,): (Path<'static>,)| {
                let mut s = clear.lock().unwrap_or_else(|e| e.into_inner());
                if s.transport.as_ref() == Some(&transport) {
                    s.transport = None;
                    s.actions.push(Action::Release);
                }
                Ok(())
            });
            b.method("Release", (), (), move |_, _: &mut (), (): ()| {
                let mut s = release.lock().unwrap_or_else(|e| e.into_inner());
                s.transport = None;
                s.actions.push(Action::Release);
                Ok(())
            });
        })
    };
    cr.insert(AGENT_PATH, &[agent], ());
    cr.insert(ENDPOINT_PATH, &[endpoint], ());
    conn.start_receive(
        MatchRule::new_method_call(),
        Box::new(move |msg, conn| {
            let _ = cr.handle_message(msg, conn);
            true
        }),
    );
    {
        let (shared, player) = (shared.clone(), player.clone());
        let rule = PropertiesPropertiesChanged::match_rule(Some(&BLUEZ.into()), None).static_clone();
        conn.add_match(rule, move |changed: PropertiesPropertiesChanged, _, msg| {
            if changed.interface_name == "org.bluez.MediaTransport1"
                && let Some(path) = msg.path()
            {
                let mut s = shared.lock().unwrap_or_else(|e| e.into_inner());
                s.transport_state(&path.into_static(), &changed.changed_properties, &player);
            }
            true
        })
        .map_err(err("signal match"))?;
    }

    // The adapter on; discoverable and pairable are the device's policy (main.conf, a pairing button).
    let a = conn.with_proxy(BLUEZ, adapter.clone(), TIMEOUT);
    a.set("org.bluez.Adapter1", "Powered", true).map_err(err("Powered"))?;
    let manager = conn.with_proxy(BLUEZ, "/org/bluez", TIMEOUT);
    let agent_path = Path::from(AGENT_PATH);
    let () = manager
        .method_call("org.bluez.AgentManager1", "RegisterAgent", (agent_path.clone(), "NoInputNoOutput"))
        .map_err(err("RegisterAgent"))?;
    let () = manager
        .method_call("org.bluez.AgentManager1", "RequestDefaultAgent", (agent_path.clone(),))
        .map_err(err("RequestDefaultAgent"))?;
    let mut props: HashMap<&str, Variant<Box<dyn RefArg>>> = HashMap::new();
    props.insert("UUID", Variant(Box::new(A2DP_SINK_UUID.to_owned())));
    props.insert("Codec", Variant(Box::new(CODEC_SBC)));
    props.insert("Capabilities", Variant(Box::new(SBC_CAPABILITIES.to_vec())));
    let endpoint_path = Path::from(ENDPOINT_PATH);
    let () = a
        .method_call("org.bluez.Media1", "RegisterEndpoint", (endpoint_path.clone(), props))
        .map_err(err("RegisterEndpoint"))?;
    println!("psalm-renderer: Bluetooth A2DP sink on {adapter}");

    let mut reader: Option<Reader> = None;
    let mut checked = Instant::now();
    let result = loop {
        if stop.load(Ordering::Acquire) {
            let _: Result<(), _> = a.method_call("org.bluez.Media1", "UnregisterEndpoint", (endpoint_path.clone(),));
            let _: Result<(), _> = manager.method_call("org.bluez.AgentManager1", "UnregisterAgent", (agent_path,));
            break Ok(());
        }
        if let Err(e) = conn.process(Duration::from_millis(200)) {
            break Err(format!("D-Bus: {e}"));
        }
        let actions = std::mem::take(&mut shared.lock().unwrap_or_else(|e| e.into_inner()).actions);
        for action in actions {
            if let Some(r) = reader.take() {
                r.stop();
            }
            if let Action::Acquire(transport) = action {
                let t = conn.with_proxy(BLUEZ, transport, TIMEOUT);
                let acquired: Result<(std::os::fd::OwnedFd, u16, u16), _> =
                    t.method_call("org.bluez.MediaTransport1", "TryAcquire", ());
                match acquired {
                    Ok((fd, mtu, _)) => match Reader::start(fd, mtu, player.clone()) {
                        Ok(r) => reader = Some(r),
                        Err(e) => eprintln!("psalm-renderer: Bluetooth: {e}"),
                    },
                    Err(e) => eprintln!("psalm-renderer: Bluetooth: TryAcquire: {}", e.message().unwrap_or("failed")),
                }
            }
        }
        if checked.elapsed() > Duration::from_secs(5) {
            checked = Instant::now();
            if bluez_owner(&conn).ok().as_ref() != Some(&owner) {
                break Err("bluetoothd went away".to_owned());
            }
        }
    };
    if let Some(r) = reader.take() {
        r.stop();
    }
    result
}

fn is_audio_service(uuid: &str) -> bool {
    let uuid = uuid.to_ascii_lowercase();
    uuid.len() == 36
        && uuid.starts_with("0000")
        && uuid.ends_with("-0000-1000-8000-00805f9b34fb")
        && u16::from_str_radix(&uuid[4..8], 16).is_ok_and(|short| AUDIO_SERVICES.contains(&short))
}

fn bluez_owner(conn: &Connection) -> Result<String, String> {
    let bus = conn.with_proxy("org.freedesktop.DBus", "/org/freedesktop/DBus", TIMEOUT);
    let (owner,): (String,) =
        bus.method_call("org.freedesktop.DBus", "GetNameOwner", (BLUEZ,)).map_err(|_| "bluetoothd is not running")?;
    Ok(owner)
}

/// The first adapter that can take media endpoints.
fn find_adapter(conn: &Connection) -> Result<Path<'static>, String> {
    let objects = conn.with_proxy(BLUEZ, "/", TIMEOUT).get_managed_objects().map_err(err("GetManagedObjects"))?;
    let mut adapters: Vec<_> = objects
        .into_iter()
        .filter(|(_, ifaces)| ifaces.contains_key("org.bluez.Adapter1") && ifaces.contains_key("org.bluez.Media1"))
        .map(|(path, _)| path)
        .collect();
    adapters.sort();
    adapters.into_iter().next().ok_or_else(|| "no Bluetooth adapter".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::Transport;
    use bt_classic_sbc::{AllocationMethod, Blocks, ChannelMode, Config, Encoder, Subbands};
    use psalm_audio::{Engine, NullMode, NullOptions, State};

    fn player(mode: NullMode) -> (Arc<Player>, Arc<psalm_audio::NullCapture>, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("a2dp-test-{}", uuid::Uuid::new_v4()));
        let engine = Engine::start_null(NullOptions { mode, file: None }).unwrap();
        let capture = engine.null_capture().unwrap();
        (Player::new(engine, &dir).unwrap(), capture, dir)
    }

    fn wait(player: &Player, state: State) {
        let end = Instant::now() + Duration::from_secs(10);
        while player.engine().state() != state && Instant::now() < end {
            thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(player.engine().state(), state, "{:?}", player.engine().error());
    }

    /// What a phone sends by default: 44.1 kHz joint stereo, 16 blocks, 8 subbands, loudness, bitpool 53.
    fn phone_config() -> Config {
        Config {
            frequency: SamplingFrequency::Hz44100,
            channel_mode: ChannelMode::JointStereo,
            blocks: Blocks::Sixteen,
            subbands: Subbands::Eight,
            allocation: AllocationMethod::Loudness,
            bitpool: 53,
        }
    }

    /// A stereo sine, `frames` SBC frames long (128 sample frames each).
    fn sine(frames: usize, offset: usize) -> Vec<i16> {
        (0..frames * 128 * 2)
            .map(|i| {
                let t = (offset * 128 + i / 2) as f32 / 44_100.0;
                let f = if i % 2 == 0 { 440.0 } else { 660.0 };
                ((t * f * std::f32::consts::TAU).sin() * 12_000.0) as i16
            })
            .collect()
    }

    /// RTP packets as a phone sends them: `per_packet` SBC frames each, sequence numbers and timestamps counting.
    fn packets(encoder: &mut Encoder, pcm: &[i16], per_packet: usize, seq: &mut u16) -> Vec<Vec<u8>> {
        let mut out = Vec::new();
        for chunk in pcm.chunks(256 * per_packet) {
            let mut p = vec![0x80, 0x60];
            p.extend_from_slice(&seq.to_be_bytes());
            p.extend_from_slice(&(u32::from(*seq) * 128 * per_packet as u32).to_be_bytes());
            p.extend_from_slice(&0x1234_5678u32.to_be_bytes());
            p.push((chunk.len() / 256) as u8);
            for frame in chunk.chunks(256) {
                let mut buf = [0u8; 256];
                let n = encoder.encode(frame, &mut buf).unwrap();
                p.extend_from_slice(&buf[..n]);
            }
            *seq = seq.wrapping_add(1);
            out.push(p);
        }
        out
    }

    fn decode_all(config: Config, pcm: &[i16]) -> Vec<i16> {
        let mut encoder = Encoder::new(config).unwrap();
        let mut decoder = Decoder::new();
        let mut out = Vec::new();
        let mut buf = [0i16; MAX_PCM_SAMPLES];
        for frame in pcm.chunks(256) {
            let mut sbc = [0u8; 256];
            let n = encoder.encode(frame, &mut sbc).unwrap();
            let f = decoder.decode(&sbc[..n], &mut buf).unwrap();
            assert_eq!(f.bytes_consumed, n);
            out.extend_from_slice(&buf[..f.samples]);
        }
        out
    }

    #[test]
    fn rtp_headers_csrcs_extensions_and_padding_are_skipped() {
        let mut p = vec![0x80, 0x60, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0x02, 0x9c];
        assert_eq!(rtp_payload(&p), Some(&[0x02, 0x9c][..]));
        // one CSRC, an extension of one word, two bytes of padding
        p = vec![0xb1, 0x60, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 9, 9, 9, 9, 0xbe, 0xde, 0, 1, 7, 7, 7, 7, 0x01, 0x9c, 0, 2];
        assert_eq!(rtp_payload(&p), Some(&[0x01, 0x9c][..]));
        assert_eq!(rtp_payload(&[0x40; 20]), None, "RTP version 1");
        assert_eq!(rtp_payload(&[0x80; 8]), None, "too short");
        assert_eq!(rtp_payload(&[0xa0, 0x60, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 5, 40]), None, "padding beyond the payload");
    }

    #[test]
    fn the_sbc_payload_header_gives_the_frame_count() {
        assert_eq!(sbc_payload(&[0x05, 0x9c, 1]), Some(SbcPayload { frames: 5, fragmented: false, data: &[0x9c, 1] }));
        assert!(sbc_payload(&[0xc3, 0x9c]).unwrap().fragmented);
        assert_eq!(sbc_payload(&[]), None);
    }

    #[test]
    fn our_capabilities_are_valid_and_cover_the_mandatory_sink_set() {
        let ours = sbc_capabilities();
        let mandatory = Capabilities::a2dp_mandatory();
        assert_eq!(ours.intersect(&mandatory).unwrap(), ours);
        assert_eq!(SBC_CAPABILITIES, [0x3f, 0xff, 2, 53]);
    }

    #[test]
    fn the_configuration_prefers_48_khz_joint_stereo_and_the_highest_bitpool() {
        // A typical phone: everything, bitpool 2..53.
        assert_eq!(select_configuration(&[0xff, 0xff, 2, 53]), Some([0x11, 0x15, 2, 53]));
        // Only 44.1 kHz stereo, bitpool up to 250 (more than a sink must take): clamped to 53.
        assert_eq!(select_configuration(&[0x22, 0xff, 2, 250]), Some([0x22, 0x15, 2, 53]));
        // Bitpool range 10..35, 16 blocks, 4 subbands and SNR only.
        assert_eq!(select_configuration(&[0x31, 0x1a, 10, 35]), Some([0x11, 0x1a, 10, 35]));
    }

    #[test]
    fn no_configuration_without_a_common_one() {
        assert_eq!(select_configuration(&[0x8f, 0xff, 2, 53]), None, "16 kHz only");
        assert_eq!(select_configuration(&[0xff, 0xff, 2]), None, "short");
        assert_eq!(select_configuration(&[0xff, 0x0f, 2, 53]), None, "no block length");
    }

    #[test]
    fn the_phone_volume_maps_on_a_cubic_curve() {
        assert_eq!(volume_percent(0), 0);
        assert_eq!(volume_percent(127), 100);
        assert_eq!(volume_percent(200), 100);
        assert_eq!(volume_percent(64), 13);
        assert_eq!(volume_percent(101), 50);
    }

    #[test]
    fn only_audio_services_are_authorized() {
        assert!(is_audio_service(A2DP_SINK_UUID));
        assert!(is_audio_service("0000110E-0000-1000-8000-00805F9B34FB"));
        assert!(!is_audio_service("00001124-0000-1000-8000-00805f9b34fb"), "HID");
        assert!(!is_audio_service("00001115-0000-1000-8000-00805f9b34fb"), "PAN");
        assert!(!is_audio_service("garbage"));
    }

    #[test]
    fn a_decoded_sine_is_close_to_the_original() {
        let pcm = sine(200, 0);
        let decoded = decode_all(phone_config(), &pcm);
        assert_eq!(decoded.len(), pcm.len());
        // SBC delays by 73 sample frames (8 subbands); compare after the delay.
        let lag = 73 * 2;
        let (mut signal, mut noise) = (0f64, 0f64);
        for (a, b) in pcm.iter().zip(&decoded[lag..]) {
            signal += f64::from(*a).powi(2);
            noise += (f64::from(*a) - f64::from(*b)).powi(2);
        }
        let snr = 10.0 * (signal / noise).log10();
        assert!(snr > 40.0, "SNR {snr:.1} dB");
    }

    #[test]
    fn a_stream_plays_every_decoded_sample_and_ends_when_dropped() {
        let (player, capture, dir) = player(NullMode::Accelerated);
        let mut sink = Sink::new(player.clone());
        let pcm = sine(100, 0);
        let mut seq = 0;
        let mut encoder = Encoder::new(phone_config()).unwrap();
        for p in packets(&mut encoder, &pcm, 5, &mut seq) {
            sink.packet(&p);
        }
        drop(sink);
        wait(&player, State::Ended);
        let expected = decode_all(phone_config(), &pcm);
        let played = capture.samples();
        assert_eq!(played.len(), expected.len());
        for (i, (a, b)) in played.iter().zip(&expected).enumerate() {
            assert!((a - f32::from(*b) / 32768.0).abs() < 2.0 / 32768.0, "sample {i}: {a} vs {b}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn broken_packets_are_skipped() {
        let (player, capture, dir) = player(NullMode::Accelerated);
        let mut sink = Sink::new(player.clone());
        let mut seq = 0;
        let mut encoder = Encoder::new(phone_config()).unwrap();
        let mut ps = packets(&mut encoder, &sine(20, 0), 4, &mut seq);
        ps[1].truncate(20); // a cut packet: its first frame is incomplete
        ps[2][12] |= 0x80; // a fragment
        sink.packet(&[0x80, 0x60]);
        for p in &ps {
            sink.packet(p);
        }
        drop(sink);
        wait(&player, State::Ended);
        assert_eq!(capture.samples().len(), 3 * 4 * 256, "the three whole packets");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn upnp_takes_the_engine_back_and_the_stream_stays_quiet() {
        let (player, _capture, dir) = player(NullMode::Realtime);
        let mut sink = Sink::new(player.clone());
        let mut encoder = Encoder::new(phone_config()).unwrap();
        let mut seq = 0;
        let mut n = 0;
        let end = Instant::now() + Duration::from_secs(10);
        while player.engine().state() != State::Playing && Instant::now() < end {
            for p in packets(&mut encoder, &sine(5, n), 5, &mut seq) {
                sink.packet(&p);
            }
            n += 5;
            thread::sleep(Duration::from_millis(14));
        }
        wait(&player, State::Playing);
        assert_eq!(player.transport(), Transport::NoMedia, "Bluetooth does not show as a UPnP track");
        let other = player.take_over();
        player.engine().stop();
        for p in packets(&mut encoder, &sine(20, n), 5, &mut seq) {
            sink.packet(&p);
        }
        thread::sleep(Duration::from_millis(200));
        assert!(player.owns(other));
        assert_ne!(player.engine().state(), State::Playing);
        drop(sink);
        let _ = std::fs::remove_dir_all(dir);
    }
}
