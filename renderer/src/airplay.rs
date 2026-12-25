// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! AirPlay: iPhones, iPads and Macs play on the renderer from the AirPlay menu, with no app.
//!
//! The protocol is the [`shairplay`] crate (mDNS, RTSP, decryption, ALAC, jitter buffer; Linux, Windows and macOS). This
//! module is the adapter between it and the player: the decoded PCM of a session goes as a live WAV stream into the same
//! engine the UPnP renderer uses, and the sender's volume slider sets the same volume.
//!
//! - A session is a [`LiveStream`]: it takes the engine over when its first samples arrive; UPnP then shows STOPPED.
//!   A UPnP Play takes it back: the session drops its audio until the sender flushes (pause, skip) and starts again.
//! - shairplay delivers from its audio thread, which must not wait: the samples go through the live stream's bounded
//!   queue to its writer thread. If the engine stalls, packets are dropped, not shairplay held.
//! - The volume is applied in software by the engine; no mixer of the system is touched.

use std::io;
use std::sync::Arc;
use std::time::Duration;

use shairplay::{AudioFormat, AudioHandler, AudioSession, RaopServer};

use crate::live::LiveStream;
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

/// One AirPlay stream: hands the samples to its live stream.
pub struct Session {
    stream: LiveStream,
}

impl Session {
    fn start(player: Arc<Player>, rate: u32, channels: u16) -> Session {
        Session { stream: LiveStream::start(player, rate, channels, QUEUE, "AirPlay") }
    }
}

impl AudioSession for Session {
    fn audio_process(&mut self, samples: &[f32]) {
        let mut pcm = Vec::with_capacity(samples.len() * 2);
        for s in samples {
            pcm.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes());
        }
        self.stream.push(pcm);
    }

    fn audio_flush(&mut self) {
        self.stream.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::Transport;
    use psalm_audio::{Engine, NullMode, NullOptions, State};
    use shairplay::AudioCodec;
    use std::thread;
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
}
