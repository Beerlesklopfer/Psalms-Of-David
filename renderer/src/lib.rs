// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! A UPnP/DLNA MediaRenderer on psalm-audio: phones (BubbleUPnP, the Psalms app, Windows "Play to", …) find it on the
//! LAN and play their music on it. Described in `docs/spec-renderer.md`.
//!
//! [`Renderer::start`] runs everything: the HTTP server (descriptions, SOAP control, eventing), SSDP discovery and a
//! thread that follows the engine. Dropping the renderer says goodbye on the network and stops.

#[cfg(all(target_os = "linux", feature = "a2dp"))]
pub mod a2dp;
pub mod airplay;
pub mod description;
pub mod gena;
pub mod http;
pub mod live;
pub mod media;
pub mod player;
pub mod soap;
pub mod ssdp;

use std::io;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use psalm_audio::Engine;

use crate::description::{AV_TRANSPORT, RENDERING_CONTROL};
use crate::gena::Events;
use crate::http::{Context, HttpServer};
use crate::player::Player;
use crate::ssdp::Ssdp;

pub struct Config {
    /// Name shown in the control points, e.g. "Abraham Box".
    pub friendly_name: String,
    /// `uuid:…`; keep it the same across restarts so that control points remember the renderer.
    pub udn: String,
    /// Address the description URL is built on and SSDP runs on.
    pub ip: Ipv4Addr,
    /// HTTP port; 0 picks a free one.
    pub port: u16,
    /// Folder for the fetched files.
    pub cache: PathBuf,
    /// Run SSDP (off in tests).
    pub ssdp: bool,
    /// AirPlay: the RTSP port, or `None` for no AirPlay.
    pub airplay: Option<u16>,
    /// Bluetooth A2DP sink through BlueZ. Only in Linux builds with the feature `a2dp`; ignored otherwise.
    pub a2dp: bool,
}

/// A stable UDN for this machine and name (UUID v5 of the machine id).
pub fn stable_udn(friendly_name: &str) -> String {
    let machine = std::fs::read_to_string("/etc/machine-id")
        .or_else(|_| std::fs::read_to_string("/var/lib/dbus/machine-id"))
        .unwrap_or_else(|_| std::env::var("HOSTNAME").unwrap_or_default());
    let seed = format!("psalm-renderer:{}:{friendly_name}", machine.trim());
    format!("uuid:{}", uuid::Uuid::new_v5(&uuid::Uuid::NAMESPACE_OID, seed.as_bytes()))
}

/// The UDN kept in `path`; on the first call a random one is made and saved there. For a box whose root file system
/// (and with it `/etc/machine-id`) is replaced by every update.
pub fn udn_from_file(path: &std::path::Path) -> io::Result<String> {
    if let Ok(text) = std::fs::read_to_string(path) {
        let text = text.trim();
        if let Some(id) = text.strip_prefix("uuid:")
            && uuid::Uuid::parse_str(id).is_ok()
        {
            return Ok(text.to_owned());
        }
    }
    let udn = format!("uuid:{}", uuid::Uuid::new_v4());
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, format!("{udn}\n"))?;
    std::fs::rename(&tmp, path)?;
    Ok(udn)
}

pub struct Renderer {
    pub player: Arc<Player>,
    pub events: Arc<Events>,
    /// URL of the device description.
    pub location: String,
    stop: Arc<AtomicBool>,
    ticker: Option<JoinHandle<()>>,
    airplay: Option<airplay::AirPlay>,
    #[cfg(all(target_os = "linux", feature = "a2dp"))]
    a2dp: Option<a2dp::A2dp>,
    // Dropped in this order: SSDP says goodbye first, then HTTP stops.
    ssdp: Option<Ssdp>,
    http: Option<HttpServer>,
}

impl Renderer {
    pub fn start(engine: Engine, config: Config) -> io::Result<Renderer> {
        let player = Player::new(engine, &config.cache)?;
        let events = Arc::new(Events::new());
        {
            let (events, weak) = (events.clone(), Arc::downgrade(&player));
            player.set_on_change(Box::new(move || {
                if let Some(p) = weak.upgrade() {
                    events.notify("/AVTransport", &http::initial_event(&p, AV_TRANSPORT));
                    events.notify("/RenderingControl", &http::initial_event(&p, RENDERING_CONTROL));
                }
            }));
        }
        let ctx = Arc::new(Context {
            player: player.clone(),
            events: events.clone(),
            friendly_name: config.friendly_name.clone(),
            udn: config.udn.clone(),
        });
        let http = HttpServer::start(SocketAddr::from((Ipv4Addr::UNSPECIFIED, config.port)), ctx)?;
        let location = format!("http://{}:{}/description.xml", config.ip, http.port);
        let ssdp = if config.ssdp { Some(Ssdp::start(config.ip, &config.udn, &location)?) } else { None };
        let airplay = match config.airplay {
            Some(port) => Some(airplay::AirPlay::start(
                player.clone(),
                airplay::Config {
                    name: config.friendly_name.clone(),
                    port,
                    device_id: airplay::device_id_from_udn(&config.udn),
                },
            )?),
            None => None,
        };
        #[cfg(all(target_os = "linux", feature = "a2dp"))]
        let a2dp = config.a2dp.then(|| a2dp::A2dp::start(player.clone()));
        let stop = Arc::new(AtomicBool::new(false));
        let ticker = {
            let (stop, player) = (stop.clone(), Arc::downgrade(&player));
            thread::spawn(move || {
                while !stop.load(Ordering::Acquire) {
                    match player.upgrade() {
                        Some(p) => p.tick(),
                        None => break,
                    }
                    thread::sleep(Duration::from_millis(200));
                }
            })
        };
        Ok(Renderer {
            player,
            events,
            location,
            stop,
            ticker: Some(ticker),
            airplay,
            #[cfg(all(target_os = "linux", feature = "a2dp"))]
            a2dp,
            ssdp,
            http: Some(http),
        })
    }

    /// The AirPlay (RTSP) port, if AirPlay runs.
    pub fn airplay_port(&self) -> Option<u16> {
        self.airplay.as_ref().map(|a| a.port)
    }

    /// Whether this build has the Bluetooth A2DP sink (Linux with the feature `a2dp`).
    pub const A2DP: bool = cfg!(all(target_os = "linux", feature = "a2dp"));

    /// The HTTP port in use.
    pub fn port(&self) -> u16 {
        self.http.as_ref().map_or(0, |h| h.port)
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(t) = self.ticker.take() {
            let _ = t.join();
        }
        #[cfg(all(target_os = "linux", feature = "a2dp"))]
        drop(self.a2dp.take());
        drop(self.airplay.take());
        drop(self.ssdp.take());
        drop(self.http.take());
    }
}
