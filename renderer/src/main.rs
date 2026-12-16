// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! `psalm-renderer [--name <name>] [--ip <address>] [--port <port>] [--cache <folder>] [--target <sink>] [--null]`
//!
//! Runs the UPnP/DLNA renderer until SIGINT or SIGTERM.

use std::net::Ipv4Addr;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use psalm_audio::{Engine, EngineOptions, NullMode, NullOptions};
use psalm_renderer::{Config, Renderer, ssdp, stable_udn};

const USAGE: &str = "usage: psalm-renderer [--name <name>] [--ip <address>] [--port <port>] [--cache <folder>] [--target <sink>] [--null]";

fn main() {
    let mut name = None;
    let mut ip: Option<Ipv4Addr> = None;
    let mut port: u16 = 49494;
    let mut cache: Option<PathBuf> = None;
    let mut target = None;
    let mut null = false;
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

    let engine = if null {
        Engine::start_null(NullOptions { mode: NullMode::Realtime, file: None })
    } else {
        Engine::start(EngineOptions { target, role: None })
    }
    .unwrap_or_else(|e| fail(&format!("audio: {e}")));

    let udn = stable_udn(&friendly_name);
    let renderer = Renderer::start(engine, Config { friendly_name: friendly_name.clone(), udn: udn.clone(), ip, port, cache, ssdp: true })
        .unwrap_or_else(|e| fail(&format!("cannot start: {e}")));
    println!("psalm-renderer: \"{friendly_name}\" {udn} at {}", renderer.location);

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

fn fail(message: &str) -> ! {
    eprintln!("psalm-renderer: {message}\n{USAGE}");
    std::process::exit(2);
}
