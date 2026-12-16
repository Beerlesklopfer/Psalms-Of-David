// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! `cargo run --example alsa_play --no-default-features --features alsa -- <file> [device]`: plays a file through ALSA.

use std::path::PathBuf;
use std::time::Duration;

use psalm_audio::{AlsaOptions, Engine, State};

fn main() {
    let mut args = std::env::args().skip(1);
    let path = PathBuf::from(args.next().expect("usage: alsa_play <file> [device]"));
    let device = args.next();
    let engine = Engine::start_alsa(AlsaOptions { device }).expect("alsa");
    engine.load(&path, Duration::ZERO, true, "alsa_play").expect("load");
    let mut last = 0;
    loop {
        let state = engine.state();
        if matches!(state, State::Ended | State::Failed | State::Idle) {
            println!("{state:?} {}", engine.error().unwrap_or_default());
            break;
        }
        let s = engine.position().as_secs();
        if s != last {
            last = s;
            println!("{state:?} {s} s / {:?}", engine.duration());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}
