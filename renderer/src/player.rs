// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The transport: what the control point set (current and next URI with their metadata), the AVTransport state, volume
//! and mute, and the psalm-audio engine that plays.
//!
//! A URI is fetched into a file in the cache folder first and then loaded into the engine, so seeking works for every
//! format psalm-audio reads. On a LAN a song arrives in well under a second; streaming while fetching is a later step
//! (see `docs/spec-renderer.md`). The next URI (`SetNextAVTransportURI`) is fetched as soon as it is set and queued in the
//! engine, which moves on to it without a gap.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::thread;
use std::time::Duration;

use psalm_audio::{Engine, State};

use crate::media::{self, format_time};
use crate::soap::escape;

/// Largest file that is fetched (an audiobook part of several hours still fits).
pub const MAX_FILE_BYTES: u64 = 2 << 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transport {
    NoMedia,
    Stopped,
    Playing,
    Paused,
    Transitioning,
}

impl Transport {
    pub fn as_str(self) -> &'static str {
        match self {
            Transport::NoMedia => "NO_MEDIA_PRESENT",
            Transport::Stopped => "STOPPED",
            Transport::Playing => "PLAYING",
            Transport::Paused => "PAUSED_PLAYBACK",
            Transport::Transitioning => "TRANSITIONING",
        }
    }
}

/// A UPnP error code with its description; the control handler turns it into a SOAP fault.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fault(pub u16, pub &'static str);

pub const TRANSITION_NOT_AVAILABLE: Fault = Fault(701, "Transition not available");
pub const SEEK_MODE_NOT_SUPPORTED: Fault = Fault(710, "Seek mode not supported");
pub const ILLEGAL_SEEK_TARGET: Fault = Fault(711, "Illegal seek target");
pub const NO_CONTENTS: Fault = Fault(716, "Resource not found");

#[derive(Default)]
struct Slot {
    uri: String,
    meta: String,
    /// The fetched file, once it is there.
    file: Option<PathBuf>,
    /// The fetch failed.
    failed: bool,
}

struct Inner {
    current: Slot,
    next: Slot,
    transport: Transport,
    error: bool,
    /// Play was asked for while the file was still on its way.
    want_play: bool,
    /// The engine has the current file loaded (playing, paused, or sought while stopped).
    loaded: bool,
    /// The engine's gapless counter last seen.
    seen_track: u64,
    volume: u8,
    mute: bool,
}

/// What a change of state calls: the eventing sends `LastChange` from it.
pub type OnChange = Box<dyn Fn() + Send + Sync>;

pub struct Player {
    engine: Engine,
    inner: Mutex<Inner>,
    cache: PathBuf,
    agent: ureq::Agent,
    /// Bumped by every new current URI; a fetch that finds another value was replaced.
    current_gen: AtomicU64,
    next_gen: AtomicU64,
    files: AtomicU64,
    on_change: OnceLock<OnChange>,
    /// Who plays on the engine: bumped by every UPnP load and by every [`Player::take_over`]. A source that took the
    /// engine over (AirPlay) stops feeding it when the value is no longer its own.
    owner: AtomicU64,
}

impl Player {
    /// A player on `engine` that fetches into `cache` (created if missing; files left from an earlier run are removed).
    pub fn new(engine: Engine, cache: &Path) -> std::io::Result<Arc<Player>> {
        fs::create_dir_all(cache)?;
        for entry in fs::read_dir(cache)?.flatten() {
            if entry.file_name().to_string_lossy().starts_with("track-") {
                let _ = fs::remove_file(entry.path());
            }
        }
        let config = ureq::Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(10)))
            .timeout_recv_response(Some(Duration::from_secs(20)))
            .user_agent(concat!("PsalmRenderer/", env!("CARGO_PKG_VERSION")))
            .build();
        let volume = (engine.volume() * 100.0).round().clamp(0.0, 100.0) as u8;
        Ok(Arc::new(Player {
            engine,
            inner: Mutex::new(Inner {
                current: Slot::default(),
                next: Slot::default(),
                transport: Transport::NoMedia,
                error: false,
                want_play: false,
                loaded: false,
                seen_track: 0,
                volume,
                mute: false,
            }),
            cache: cache.to_owned(),
            agent: config.into(),
            current_gen: AtomicU64::new(0),
            next_gen: AtomicU64::new(0),
            files: AtomicU64::new(0),
            on_change: OnceLock::new(),
            owner: AtomicU64::new(0),
        }))
    }

    /// Sets what runs on every change of state (once; later calls are ignored).
    pub fn set_on_change(&self, f: OnChange) {
        let _ = self.on_change.set(f);
    }

    fn changed(&self) {
        if let Some(f) = self.on_change.get() {
            f();
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn engine(&self) -> &Engine {
        &self.engine
    }

    /// Another source (AirPlay) takes the engine over: what UPnP played stops, the transport shows STOPPED. Returns the
    /// owner value; the source plays only while [`Player::owns`] says so, until UPnP plays again.
    pub fn take_over(&self) -> u64 {
        let epoch = self.owner.fetch_add(1, Ordering::AcqRel) + 1;
        let mut inner = self.lock();
        inner.want_play = false;
        inner.loaded = false;
        let changed = matches!(inner.transport, Transport::Playing | Transport::Paused | Transport::Transitioning);
        if changed {
            inner.transport = Transport::Stopped;
        }
        drop(inner);
        if changed {
            self.changed();
        }
        epoch
    }

    /// Does the source that took the engine over with `epoch` still own it?
    pub fn owns(&self, epoch: u64) -> bool {
        self.owner.load(Ordering::Acquire) == epoch
    }

    // ---- AVTransport ----

    pub fn set_uri(self: &Arc<Self>, uri: &str, meta: &str) -> Result<(), Fault> {
        let uri = uri.trim();
        let generation = self.current_gen.fetch_add(1, Ordering::AcqRel) + 1;
        let mut inner = self.lock();
        let was_playing = matches!(inner.transport, Transport::Playing | Transport::Transitioning);
        self.engine.stop();
        inner.loaded = false;
        remove(inner.current.file.take());
        inner.current = Slot { uri: uri.to_owned(), meta: meta.to_owned(), file: None, failed: false };
        inner.error = false;
        if uri.is_empty() {
            inner.transport = Transport::NoMedia;
            inner.want_play = false;
        } else {
            // A URI set while playing plays at once; otherwise the control point sends Play.
            inner.want_play = was_playing;
            inner.transport = if was_playing { Transport::Transitioning } else { Transport::Stopped };
            self.fetch(uri.to_owned(), generation, false);
        }
        drop(inner);
        self.changed();
        Ok(())
    }

    pub fn set_next_uri(self: &Arc<Self>, uri: &str, meta: &str) -> Result<(), Fault> {
        let uri = uri.trim();
        let generation = self.next_gen.fetch_add(1, Ordering::AcqRel) + 1;
        let mut inner = self.lock();
        self.engine.clear_next();
        remove(inner.next.file.take());
        inner.next = Slot { uri: uri.to_owned(), meta: meta.to_owned(), file: None, failed: false };
        if !uri.is_empty() {
            self.fetch(uri.to_owned(), generation, true);
        }
        drop(inner);
        self.changed();
        Ok(())
    }

    pub fn play(&self) -> Result<(), Fault> {
        let mut inner = self.lock();
        match inner.transport {
            Transport::NoMedia => return Err(NO_CONTENTS),
            Transport::Playing => return Ok(()),
            _ => {}
        }
        if inner.loaded {
            self.owner.fetch_add(1, Ordering::AcqRel);
            self.engine.play();
            inner.transport = Transport::Playing;
        } else if let Some(file) = inner.current.file.clone() {
            self.load(&mut inner, &file, Duration::ZERO, true);
        } else if inner.current.failed {
            return Err(NO_CONTENTS);
        } else {
            inner.want_play = true;
            inner.transport = Transport::Transitioning;
        }
        drop(inner);
        self.changed();
        Ok(())
    }

    pub fn pause(&self) -> Result<(), Fault> {
        let mut inner = self.lock();
        match inner.transport {
            Transport::Playing if inner.loaded => {
                self.engine.pause();
                inner.transport = Transport::Paused;
            }
            Transport::Paused => return Ok(()),
            Transport::Transitioning => {
                inner.want_play = false;
                inner.transport = Transport::Stopped;
            }
            _ => return Err(TRANSITION_NOT_AVAILABLE),
        }
        drop(inner);
        self.changed();
        Ok(())
    }

    pub fn stop(&self) -> Result<(), Fault> {
        let mut inner = self.lock();
        if inner.transport == Transport::NoMedia {
            return Ok(());
        }
        self.engine.stop();
        inner.loaded = false;
        inner.want_play = false;
        inner.transport = Transport::Stopped;
        drop(inner);
        self.changed();
        Ok(())
    }

    pub fn seek(&self, unit: &str, target: &str) -> Result<(), Fault> {
        let to = match unit {
            "REL_TIME" | "ABS_TIME" => media::parse_time(target).ok_or(ILLEGAL_SEEK_TARGET)?,
            "TRACK_NR" if target.trim() == "1" || target.trim() == "0" => Duration::ZERO,
            "TRACK_NR" => return Err(ILLEGAL_SEEK_TARGET),
            _ => return Err(SEEK_MODE_NOT_SUPPORTED),
        };
        let mut inner = self.lock();
        if let Some(d) = self.engine.duration()
            && inner.loaded
            && to > d
        {
            return Err(ILLEGAL_SEEK_TARGET);
        }
        if inner.loaded {
            self.engine.seek(to);
        } else if let Some(file) = inner.current.file.clone() {
            // Seeking while stopped: load paused at the target; Play then starts there.
            let transport = inner.transport;
            self.load(&mut inner, &file, to, false);
            inner.transport = transport;
        } else {
            return Err(TRANSITION_NOT_AVAILABLE);
        }
        drop(inner);
        self.changed();
        Ok(())
    }

    /// Moves on to the next URI, if one is set.
    pub fn next(self: &Arc<Self>) -> Result<(), Fault> {
        let (uri, meta, playing) = {
            let inner = self.lock();
            if inner.next.uri.is_empty() {
                return Err(TRANSITION_NOT_AVAILABLE);
            }
            (inner.next.uri.clone(), inner.next.meta.clone(), inner.transport == Transport::Playing)
        };
        self.set_next_uri("", "")?;
        self.set_uri(&uri, &meta)?;
        if playing { self.play() } else { Ok(()) }
    }

    /// Back to the start of the current URI.
    pub fn previous(&self) -> Result<(), Fault> {
        self.seek("REL_TIME", "0:00:00")
    }

    fn load(&self, inner: &mut Inner, file: &Path, start: Duration, play: bool) {
        self.owner.fetch_add(1, Ordering::AcqRel);
        let title = media::didl_title(&inner.current.meta).unwrap_or_else(|| "UPnP".to_owned());
        let name = match media::didl_artist(&inner.current.meta) {
            Some(artist) => format!("{title} - {artist}"),
            None => title,
        };
        match self.engine.load(file, start, play, &name) {
            Ok(_) => {
                inner.loaded = true;
                inner.want_play = false;
                inner.transport = if play { Transport::Playing } else { Transport::Paused };
                if let Some(next) = inner.next.file.clone() {
                    let _ = self.engine.enqueue_next(&next);
                }
            }
            Err(e) => {
                eprintln!("psalm-renderer: cannot load {}: {e}", file.display());
                inner.loaded = false;
                inner.error = true;
                inner.transport = Transport::Stopped;
            }
        }
    }

    /// Fetches `uri` into the cache on a thread of its own, then hands the file over.
    fn fetch(self: &Arc<Self>, uri: String, generation: u64, next: bool) {
        let me = self.clone();
        let n = self.files.fetch_add(1, Ordering::AcqRel);
        thread::spawn(move || {
            let counter = if next { &me.next_gen } else { &me.current_gen };
            let result = me.download(&uri, n, || counter.load(Ordering::Acquire) == generation);
            me.fetched(result, &uri, generation, next);
        });
    }

    fn download(&self, uri: &str, n: u64, still_wanted: impl Fn() -> bool) -> Result<PathBuf, String> {
        let mut response = self.agent.get(uri).call().map_err(|e| e.to_string())?;
        let content_type = response.headers().get("content-type").and_then(|v| v.to_str().ok()).map(str::to_owned);
        let path = self.cache.join(format!("track-{n}.{}", media::extension(content_type.as_deref(), uri)));
        let mut file = File::create(&path).map_err(|e| e.to_string())?;
        let mut reader = response.body_mut().as_reader();
        let mut buf = vec![0u8; 64 * 1024];
        let mut total: u64 = 0;
        loop {
            if !still_wanted() {
                drop(file);
                let _ = fs::remove_file(&path);
                return Err("replaced".into());
            }
            let got = reader.read(&mut buf).map_err(|e| e.to_string())?;
            if got == 0 {
                break;
            }
            total += got as u64;
            if total > MAX_FILE_BYTES {
                drop(file);
                let _ = fs::remove_file(&path);
                return Err("file too large".into());
            }
            file.write_all(&buf[..got]).map_err(|e| e.to_string())?;
        }
        file.flush().map_err(|e| e.to_string())?;
        Ok(path)
    }

    fn fetched(&self, result: Result<PathBuf, String>, uri: &str, generation: u64, next: bool) {
        let counter = if next { &self.next_gen } else { &self.current_gen };
        let mut inner = self.lock();
        if counter.load(Ordering::Acquire) != generation {
            if let Ok(path) = result {
                let _ = fs::remove_file(path);
            }
            return;
        }
        match (result, next) {
            (Ok(path), true) => {
                inner.next.file = Some(path.clone());
                if inner.loaded {
                    let _ = self.engine.enqueue_next(&path);
                }
                return;
            }
            (Ok(path), false) => {
                inner.current.file = Some(path.clone());
                if inner.want_play {
                    self.load(&mut inner, &path, Duration::ZERO, true);
                }
            }
            (Err(e), slot_is_next) => {
                if e != "replaced" {
                    eprintln!("psalm-renderer: cannot fetch {uri}: {e}");
                }
                if slot_is_next {
                    inner.next.failed = true;
                    return;
                }
                inner.current.failed = true;
                inner.error = true;
                inner.want_play = false;
                inner.transport = Transport::Stopped;
            }
        }
        drop(inner);
        self.changed();
    }

    /// Follows the engine: the gapless move to the next file, the end of a file, a failure. Called a few times a second.
    pub fn tick(&self) {
        let mut inner = self.lock();
        let mut changed = false;
        let track = self.engine.track_generation();
        if track != inner.seen_track {
            inner.seen_track = track;
            if inner.loaded && !inner.next.uri.is_empty() {
                remove(inner.current.file.take());
                inner.current = std::mem::take(&mut inner.next);
                self.next_gen.fetch_add(1, Ordering::AcqRel);
                self.current_gen.fetch_add(1, Ordering::AcqRel);
                changed = true;
            }
        }
        if inner.loaded {
            match self.engine.state() {
                State::Ended => {
                    inner.loaded = false;
                    inner.transport = Transport::Stopped;
                    changed = true;
                }
                State::Failed => {
                    eprintln!("psalm-renderer: playback failed: {}", self.engine.error().unwrap_or_default());
                    inner.loaded = false;
                    inner.error = true;
                    inner.transport = Transport::Stopped;
                    changed = true;
                }
                _ => {}
            }
        }
        drop(inner);
        if changed {
            self.changed();
        }
    }

    // ---- state for the actions and events ----

    pub fn transport(&self) -> Transport {
        self.lock().transport
    }

    pub fn transport_info(&self) -> (Transport, bool) {
        let inner = self.lock();
        (inner.transport, inner.error)
    }

    /// Current URI and metadata, next URI and metadata.
    pub fn media(&self) -> (String, String, String, String) {
        let inner = self.lock();
        (inner.current.uri.clone(), inner.current.meta.clone(), inner.next.uri.clone(), inner.next.meta.clone())
    }

    /// Position and length; zero and `None` when nothing is loaded.
    pub fn position(&self) -> (Duration, Option<Duration>) {
        let loaded = self.lock().loaded;
        if loaded { (self.engine.position(), self.engine.duration()) } else { (Duration::ZERO, None) }
    }

    pub fn actions(&self) -> String {
        let inner = self.lock();
        let mut a: Vec<&str> = match inner.transport {
            Transport::NoMedia => vec![],
            Transport::Stopped => vec!["Play", "Seek"],
            Transport::Playing => vec!["Pause", "Stop", "Seek"],
            Transport::Paused => vec!["Play", "Stop", "Seek"],
            Transport::Transitioning => vec!["Stop"],
        };
        if !inner.next.uri.is_empty() && inner.transport != Transport::NoMedia {
            a.push("Next");
        }
        a.join(",")
    }

    // ---- RenderingControl ----

    pub fn volume(&self) -> u8 {
        self.lock().volume
    }

    pub fn set_volume(&self, volume: u8) {
        let volume = volume.min(100);
        let mut inner = self.lock();
        inner.volume = volume;
        if !inner.mute {
            self.engine.set_volume(f32::from(volume) / 100.0);
        }
        drop(inner);
        self.changed();
    }

    pub fn mute(&self) -> bool {
        self.lock().mute
    }

    pub fn set_mute(&self, mute: bool) {
        let mut inner = self.lock();
        inner.mute = mute;
        self.engine.set_volume(if mute { 0.0 } else { f32::from(inner.volume) / 100.0 });
        drop(inner);
        self.changed();
    }

    /// The `LastChange` event of AVTransport (unescaped; the eventing escapes it into the property).
    pub fn av_transport_last_change(&self) -> String {
        let (transport, error) = self.transport_info();
        let (uri, meta, next_uri, next_meta) = self.media();
        let (_, duration) = self.position();
        let duration = duration.map(format_time).unwrap_or_else(|| "0:00:00".into());
        let tracks = if uri.is_empty() { "0" } else { "1" };
        let actions = self.actions();
        let v = |name: &str, value: &str| format!("<{name} val=\"{}\"/>", escape(value));
        let medium = if uri.is_empty() { "NONE" } else { "NETWORK" };
        [
            "<Event xmlns=\"urn:schemas-upnp-org:metadata-1-0/AVT/\"><InstanceID val=\"0\">".to_owned(),
            v("TransportState", transport.as_str()),
            v("TransportStatus", if error { "ERROR_OCCURRED" } else { "OK" }),
            v("TransportPlaySpeed", "1"),
            v("CurrentPlayMode", "NORMAL"),
            v("PlaybackStorageMedium", medium),
            v("NumberOfTracks", tracks),
            v("CurrentTrack", tracks),
            v("CurrentTrackDuration", &duration),
            v("CurrentMediaDuration", &duration),
            v("AVTransportURI", &uri),
            v("AVTransportURIMetaData", &meta),
            v("CurrentTrackURI", &uri),
            v("CurrentTrackMetaData", &meta),
            v("NextAVTransportURI", &next_uri),
            v("NextAVTransportURIMetaData", &next_meta),
            v("CurrentTransportActions", &actions),
            "</InstanceID></Event>".to_owned(),
        ]
        .concat()
    }

    /// The `LastChange` event of RenderingControl.
    pub fn rendering_control_last_change(&self) -> String {
        format!(
            "<Event xmlns=\"urn:schemas-upnp-org:metadata-1-0/RCS/\"><InstanceID val=\"0\"><Volume channel=\"Master\" val=\"{}\"/>\
             <Mute channel=\"Master\" val=\"{}\"/><PresetNameList val=\"FactoryDefaults\"/></InstanceID></Event>",
            self.volume(),
            u8::from(self.mute())
        )
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        let inner = self.inner.get_mut().unwrap_or_else(|e| e.into_inner());
        remove(inner.current.file.take());
        remove(inner.next.file.take());
    }
}

fn remove(file: Option<PathBuf>) {
    if let Some(f) = file {
        let _ = fs::remove_file(f);
    }
}
