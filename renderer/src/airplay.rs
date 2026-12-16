// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! AirPlay: iPhones, iPads and Macs play on the renderer from the AirPlay menu, with no app.
//!
//! The protocol is the [`shairplay`] crate (mDNS, RTSP, decryption, ALAC, jitter buffer; Linux, Windows and macOS). This
//! module is the adapter between it and the player: the decoded PCM of a session goes as a live WAV stream into the same
//! engine the UPnP renderer uses, and the sender's volume slider sets the same volume.
//!
//! - A session takes the engine over when its first samples arrive ([`Player::take_over`]); UPnP then shows STOPPED.
//!   A UPnP Play takes it back: the session drops its audio until the sender flushes (pause, skip) and starts again.
//! - shairplay delivers from its audio thread, which must not wait: the samples go through a bounded queue to a writer
//!   thread that feeds the engine. If the engine stalls, the queue is full and packets are dropped, not shairplay held.
//! - The volume is applied in software by the engine; no mixer of the system is touched.

use std::io;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::thread;
use std::time::Duration;

use shairplay::{AudioFormat, AudioHandler, AudioSession, RaopServer};

use crate::player::Player;

/// Chunks the queue between shairplay and the engine holds (a chunk is one packet, about 8 ms): a bit over two seconds.
const QUEUE: usize = 300;

pub struct Config {
    pub name: String,
    /// RTSP port.
    pub port: u16,
    /// The hardware address the receiver is announced with.
    pub device_id: [u8; 6],
}

/// A device id from the renderer's UDN: stable as long as the UDN is, a locally administered unicast address.
pub fn device_id_from_udn(udn: &str) -> [u8; 6] {
    let id = uuid::Uuid::parse_str(udn.trim_start_matches("uuid:")).map(|u| *u.as_bytes()).unwrap_or([0x42; 16]);
    let mut d = [0u8; 6];
    d.copy_from_slice(&id[10..16]);
    d[0] = (d[0] | 0x02) & 0xfe;
    d
}

/// AirPlay volume (dB, -30 .. 0, -144 for mute) as the renderer's percent: the amplitude factor.
pub fn volume_percent(db: f32) -> u8 {
    if db <= -100.0 { 0 } else { (10f32.powf(db.clamp(-30.0, 0.0) / 20.0) * 100.0).round().clamp(0.0, 100.0) as u8 }
}

/// The running AirPlay receiver; stops when dropped.
pub struct AirPlay {
    pub port: u16,
    runtime: Option<tokio::runtime::Runtime>,
    server: Option<RaopServer>,
}

impl AirPlay {
    pub fn start(player: Arc<Player>, config: Config) -> io::Result<AirPlay> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("airplay")
            .enable_all()
            .build()?;
        let mut server = RaopServer::builder()
            .name(config.name)
            .hwaddr(config.device_id.to_vec())
            .port(config.port)
            .build(Arc::new(Handler { player }))
            .map_err(io::Error::other)?;
        runtime.block_on(server.start()).map_err(io::Error::other)?;
        Ok(AirPlay { port: config.port, runtime: Some(runtime), server: Some(server) })
    }
}

impl Drop for AirPlay {
    fn drop(&mut self) {
        if let (Some(rt), Some(mut server)) = (self.runtime.take(), self.server.take()) {
            rt.block_on(server.stop());
            rt.shutdown_timeout(Duration::from_secs(2));
        }
    }
}

/// What shairplay calls: makes a session per stream, follows the volume slider.
pub struct Handler {
    pub player: Arc<Player>,
}

impl AudioHandler for Handler {
    fn audio_init(&self, format: AudioFormat) -> Box<dyn AudioSession> {
        Box::new(Session::start(self.player.clone(), format.sample_rate, u16::from(format.channels)))
    }

    fn on_volume(&self, volume: f32) {
        self.player.set_volume(volume_percent(volume));
    }

    fn on_error(&self, error: &shairplay::ShairplayError) {
        eprintln!("psalm-renderer: AirPlay: {error}");
    }
}

enum Msg {
    Pcm(Vec<u8>),
    Flush,
}

/// One AirPlay stream: hands the samples to its writer thread.
pub struct Session {
    tx: SyncSender<Msg>,
}

impl Session {
    fn start(player: Arc<Player>, rate: u32, channels: u16) -> Session {
        let (tx, rx) = sync_channel(QUEUE);
        let _ = thread::Builder::new()
            .name("airplay-writer".into())
            .spawn(move || Writer { player, rate, channels, epoch: None, lost: false }.run(rx));
        Session { tx }
    }
}

impl AudioSession for Session {
    fn audio_process(&mut self, samples: &[f32]) {
        let mut pcm = Vec::with_capacity(samples.len() * 2);
        for s in samples {
            pcm.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes());
        }
        match self.tx.try_send(Msg::Pcm(pcm)) {
            Ok(()) | Err(TrySendError::Full(_)) | Err(TrySendError::Disconnected(_)) => {}
        }
    }

    fn audio_flush(&mut self) {
        let _ = self.tx.try_send(Msg::Flush);
    }
}

/// Feeds the engine from the queue of one session; ends the stream when the session is dropped.
struct Writer {
    player: Arc<Player>,
    rate: u32,
    channels: u16,
    /// The owner value from taking the engine over, while the stream is ours.
    epoch: Option<u64>,
    /// UPnP took the engine back: drop the audio until a flush.
    lost: bool,
}

impl Writer {
    fn run(mut self, rx: Receiver<Msg>) {
        while let Ok(msg) = rx.recv() {
            match msg {
                Msg::Pcm(pcm) => self.push(&pcm),
                Msg::Flush => {
                    if let Some(e) = self.epoch.take()
                        && self.player.owns(e)
                    {
                        self.player.engine().stop();
                    }
                    self.lost = false;
                }
            }
        }
        if let Some(e) = self.epoch.take()
            && self.player.owns(e)
        {
            let _ = self.player.engine().stream_end();
        }
    }

    fn push(&mut self, pcm: &[u8]) {
        if self.lost {
            return;
        }
        let engine = self.player.engine();
        let epoch = match self.epoch {
            Some(e) if self.player.owns(e) => e,
            Some(_) => {
                self.epoch = None;
                self.lost = true;
                return;
            }
            None => {
                let e = self.player.take_over();
                if engine.load_stream(true, "AirPlay").is_err() {
                    return;
                }
                self.epoch = Some(e);
                self.write(&wav_header(self.rate, self.channels), e);
                e
            }
        };
        self.write(pcm, epoch);
    }

    /// Pushes all of `data`, waiting while the engine's queue is full, as long as the engine is ours.
    fn write(&self, mut data: &[u8], epoch: u64) {
        let engine = self.player.engine();
        while !data.is_empty() && self.player.owns(epoch) {
            match engine.stream_push(data) {
                Ok(0) => thread::sleep(Duration::from_millis(5)),
                Ok(n) => data = &data[n..],
                Err(_) => return,
            }
        }
    }
}

/// A WAV header for 16-bit PCM whose sizes are left open: the engine reads it as a live stream.
fn wav_header(rate: u32, channels: u16) -> Vec<u8> {
    let block = channels * 2;
    let mut h = Vec::with_capacity(44);
    h.extend_from_slice(b"RIFF");
    h.extend_from_slice(&u32::MAX.to_le_bytes());
    h.extend_from_slice(b"WAVEfmt ");
    h.extend_from_slice(&16u32.to_le_bytes());
    h.extend_from_slice(&1u16.to_le_bytes());
    h.extend_from_slice(&channels.to_le_bytes());
    h.extend_from_slice(&rate.to_le_bytes());
    h.extend_from_slice(&(rate * u32::from(block)).to_le_bytes());
    h.extend_from_slice(&block.to_le_bytes());
    h.extend_from_slice(&16u16.to_le_bytes());
    h.extend_from_slice(b"data");
    h.extend_from_slice(&(u32::MAX - 36).to_le_bytes());
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::Transport;
    use psalm_audio::{Engine, NullMode, NullOptions, State};
    use shairplay::AudioCodec;
    use std::time::Instant;

    fn player(mode: NullMode) -> (Arc<Player>, Arc<psalm_audio::NullCapture>, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("airplay-test-{}", uuid::Uuid::new_v4()));
        let engine = Engine::start_null(NullOptions { mode, file: None }).unwrap();
        let capture = engine.null_capture().unwrap();
        (Player::new(engine, &dir).unwrap(), capture, dir)
    }

    fn format() -> AudioFormat {
        AudioFormat { codec: AudioCodec::Pcm, bits: 32, channels: 2, sample_rate: 44_100 }
    }

    /// 352 frames of a stereo sine, as shairplay hands out a packet.
    fn packet(n: usize) -> Vec<f32> {
        (0..352 * 2).map(|i| ((n * 352 + i / 2) as f32 * 0.0627).sin() * 0.5).collect()
    }

    fn wait(player: &Player, state: State) {
        let end = Instant::now() + Duration::from_secs(10);
        while player.engine().state() != state && Instant::now() < end {
            thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(player.engine().state(), state, "{:?}", player.engine().error());
    }

    #[test]
    fn a_session_plays_every_sample_and_ends_when_dropped() {
        let (player, capture, dir) = player(NullMode::Accelerated);
        let handler = Handler { player: player.clone() };
        let mut session = handler.audio_init(format());
        let mut sent = Vec::new();
        for n in 0..40 {
            let p = packet(n);
            sent.extend_from_slice(&p);
            session.audio_process(&p);
        }
        drop(session);
        wait(&player, State::Ended);
        let played = capture.samples();
        assert_eq!(played.len(), sent.len());
        for (i, (a, b)) in played.iter().zip(&sent).enumerate() {
            assert!((a - b).abs() < 2.0 / 32768.0, "sample {i}: {a} vs {b}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_volume_slider_sets_the_player_volume() {
        let (player, _capture, dir) = player(NullMode::Accelerated);
        let handler = Handler { player: player.clone() };
        handler.on_volume(-6.0);
        assert_eq!(player.volume(), 50);
        handler.on_volume(0.0);
        assert_eq!(player.volume(), 100);
        handler.on_volume(-144.0);
        assert_eq!(player.volume(), 0);
        assert_eq!(volume_percent(-30.0), 3);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_flush_stops_and_the_next_samples_start_a_new_stream() {
        let (player, capture, dir) = player(NullMode::Accelerated);
        let handler = Handler { player: player.clone() };
        let mut session = handler.audio_init(format());
        for n in 0..10 {
            session.audio_process(&packet(n));
        }
        thread::sleep(Duration::from_millis(200));
        session.audio_flush();
        thread::sleep(Duration::from_millis(200));
        let before = capture.samples().len();
        for n in 0..10 {
            session.audio_process(&packet(n));
        }
        drop(session);
        wait(&player, State::Ended);
        assert_eq!(capture.samples().len(), before + 10 * 352 * 2, "the new stream plays from its start");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn upnp_takes_the_engine_back_and_the_session_stays_quiet() {
        let (player, _capture, dir) = player(NullMode::Realtime);
        let handler = Handler { player: player.clone() };
        let mut session = handler.audio_init(format());
        let mut n = 0;
        let end = Instant::now() + Duration::from_secs(10);
        while player.engine().state() != State::Playing && Instant::now() < end {
            session.audio_process(&packet(n));
            n += 1;
            thread::sleep(Duration::from_millis(8));
        }
        wait(&player, State::Playing);
        assert_eq!(player.transport(), Transport::NoMedia, "AirPlay does not show as a UPnP track");
        // UPnP (or anything else) takes the engine over: AirPlay stops feeding it.
        let other = player.take_over();
        player.engine().stop();
        for k in 0..20 {
            session.audio_process(&packet(n + k));
        }
        thread::sleep(Duration::from_millis(200));
        assert!(player.owns(other));
        assert_ne!(player.engine().state(), State::Playing);
        drop(session);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn device_ids_are_stable_local_unicast_addresses() {
        let a = device_id_from_udn("uuid:1e50a4da-169d-4299-b6b3-e58d0813bd32");
        assert_eq!(a, device_id_from_udn("uuid:1e50a4da-169d-4299-b6b3-e58d0813bd32"));
        assert_eq!(a[0] & 0x03, 0x02);
    }

    #[test]
    fn the_wav_header_follows_the_format() {
        let h = wav_header(48_000, 2);
        assert_eq!(h.len(), 44);
        assert_eq!(u32::from_le_bytes(h[24..28].try_into().unwrap()), 48_000);
        assert_eq!(u32::from_le_bytes(h[28..32].try_into().unwrap()), 192_000);
    }
}
