// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! `psalm-renderer [--name <name>] [--ip <address>] [--port <port>] [--cache <folder>] [--target <sink>] [--alsa <device>] [--udn-file <file>] [--airplay-port <port>] [--no-airplay] [--no-bluetooth] [--null]`
//!
//! Runs the UPnP/DLNA renderer until SIGINT or SIGTERM.

use std::net::Ipv4Addr;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use psalm_audio::{Engine, NullMode, NullOptions};
use psalm_renderer::{Config, Renderer, ssdp, stable_udn, udn_from_file};

const USAGE: &str =
    "usage: psalm-renderer [--name <name>] [--ip <address>] [--port <port>] [--cache <folder>] [--target <sink>] [--alsa <device>] [--udn-file <file>] [--airplay-port <port>] [--no-airplay] [--no-bluetooth] [--null]";

fn main() {
    let mut name = None;
    let mut ip: Option<Ipv4Addr> = None;
    let mut port: u16 = 49494;
    let mut cache: Option<PathBuf> = None;
    let mut target = None;
    let mut null = false;
    let mut alsa: Option<String> = None;
    let mut udn_file: Option<PathBuf> = None;
    let mut airplay: Option<u16> = Some(5000);
    let mut a2dp = Renderer::A2DP;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut value = || args.next().unwrap_or_else(|| fail(&format!("{a} needs a value")));
        match a.as_str() {
            "--name" => name = Some(value()),
            "--ip" => ip = Some(value().parse().unwrap_or_else(|_| fail("--ip needs an IPv4 address"))),
            "--port" => port = value().parse().unwrap_or_else(|_| fail("--port needs a number")),
            "--cache" => cache = Some(PathBuf::from(value())),
            "--target" => target = Some(value()),
            "--null" => null = true,
            "--alsa" => alsa = Some(value()),
            "--udn-file" => udn_file = Some(PathBuf::from(value())),
            "--airplay-port" => airplay = Some(value().parse().unwrap_or_else(|_| fail("--airplay-port needs a number"))),
            "--no-airplay" => airplay = None,
            "--no-bluetooth" => a2dp = false,
            "-h" | "--help" => {
                println!("{USAGE}");
                return;
            }
            other => fail(&format!("unknown argument: {other}")),
        }
    }
    let friendly_name = name.unwrap_or_else(|| {
        let host = std::fs::read_to_string("/etc/hostname").map(|h| h.trim().to_owned()).unwrap_or_default();
        if host.is_empty() { "Psalm Renderer".to_owned() } else { format!("Psalm Renderer ({host})") }
    });
    let ip = ip.or_else(ssdp::default_ipv4).unwrap_or_else(|| fail("no IPv4 address found; give one with --ip"));
    let cache = cache.unwrap_or_else(|| {
        let base = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
        base.join("psalm-renderer")
    });

    let engine = if null { Engine::start_null(NullOptions { mode: NullMode::Realtime, file: None }) } else { start_output(target, alsa) }
        .unwrap_or_else(|e| fail(&format!("audio: {e}")));

    let udn = match &udn_file {
        Some(path) => udn_from_file(path).unwrap_or_else(|e| fail(&format!("{}: {e}", path.display()))),
        None => stable_udn(&friendly_name),
    };
    let renderer = Renderer::start(engine, Config { friendly_name: friendly_name.clone(), udn: udn.clone(), ip, port, cache, ssdp: true, airplay, a2dp })
        .unwrap_or_else(|e| fail(&format!("cannot start: {e}")));
    println!("psalm-renderer: \"{friendly_name}\" {udn} at {}", renderer.location);
    if let Some(port) = renderer.airplay_port() {
        println!("psalm-renderer: AirPlay on port {port}");
    }

    let stop = Arc::new(AtomicBool::new(false));
    for signal in [signal_hook::consts::SIGINT, signal_hook::consts::SIGTERM] {
        signal_hook::flag::register(signal, stop.clone()).unwrap_or_else(|e| fail(&format!("signal: {e}")));
    }
    while !stop.load(Ordering::Acquire) {
        std::thread::sleep(Duration::from_millis(200));
    }
    println!("psalm-renderer: stopping");
    drop(renderer);
}

/// ALSA if a device was given, PipeWire otherwise.
#[cfg(all(feature = "pipewire", feature = "alsa"))]
fn start_output(target: Option<String>, alsa: Option<String>) -> Result<Engine, psalm_audio::Error> {
    match alsa {
        Some(device) => Engine::start_alsa(psalm_audio::AlsaOptions { device: Some(device) }),
        None => Engine::start(psalm_audio::EngineOptions { target, role: None }),
    }
}

#[cfg(all(feature = "pipewire", not(feature = "alsa")))]
fn start_output(target: Option<String>, alsa: Option<String>) -> Result<Engine, psalm_audio::Error> {
    if alsa.is_some() {
        fail("built without ALSA (feature `alsa`)");
    }
    Engine::start(psalm_audio::EngineOptions { target, role: None })
}

/// Only ALSA built in: `--alsa` picks the device, otherwise `default` (or `PSALM_ALSA_DEVICE`).
#[cfg(all(feature = "alsa", not(feature = "pipewire")))]
fn start_output(target: Option<String>, alsa: Option<String>) -> Result<Engine, psalm_audio::Error> {
    if target.is_some() {
        fail("--target is for PipeWire; this build plays through ALSA (--alsa <device>)");
    }
    Engine::start_alsa(psalm_audio::AlsaOptions { device: alsa })
}

#[cfg(not(any(feature = "pipewire", feature = "alsa")))]
fn start_output(_target: Option<String>, _alsa: Option<String>) -> Result<Engine, psalm_audio::Error> {
    fail("built without an audio output; use --null or build with feature `pipewire` or `alsa`")
}

fn fail(message: &str) -> ! {
    eprintln!("psalm-renderer: {message}\n{USAGE}");
    std::process::exit(2);
}
