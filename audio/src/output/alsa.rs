// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The ALSA output, for boards without PipeWire (the Abraham Box).
//!
//! The engine thread is a plain command loop like the null output's. Every stream gets a writer thread that pulls the
//! core's `process` closure and writes to the PCM in blocking mode, so the device sets the pace. The stream asks for the
//! file's own rate and channel count as 32-bit floats; on the `default` device (or any `plug:` device) alsa-lib converts
//! to what the card takes. The volume is applied to the samples here: plain ALSA has no per-stream volume.
//!
//! Pausing drops what the device still holds (a fifth of a second at most) and prepares it again on resume; the
//! position may run ahead of what was heard by that much.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use alsa::pcm::{Access, Format, HwParams, PCM};
use alsa::{Direction, ValueOr};

use super::{CommandSink, OutStream, Output, ProcessFn, Started, StreamFactory, StreamSpec};
use crate::Error;
use crate::core::Core;
use crate::engine::{Command, Shared};

/// Frames per write.
const PERIOD_FRAMES: usize = 1024;
/// How much the device buffers: enough for a small board that is busy decoding, short enough that pause and seek react
/// at once.
const BUFFER_US: u32 = 200_000;
const PERIOD_US: u32 = 50_000;

#[derive(Debug, Clone)]
pub struct AlsaOptions {
    /// The PCM to open, e.g. `default`, `plughw:0,0`. `None` is `default`, or the environment variable
    /// `PSALM_ALSA_DEVICE`.
    pub device: Option<String>,
}

pub struct AlsaOutput {
    pub options: AlsaOptions,
}

impl Output for AlsaOutput {
    fn start(self: Box<Self>, shared: Arc<Shared>) -> Result<Started, Error> {
        let (tx, rx) = mpsc::channel::<Command>();
        let tx = Mutex::new(tx);
        let sink: CommandSink = Arc::new(move |cmd| tx.lock().map(|t| t.send(cmd).is_ok()).unwrap_or(false));
        let device = self.options.device.or_else(|| std::env::var("PSALM_ALSA_DEVICE").ok()).unwrap_or_else(|| "default".to_owned());
        let (ready_tx, ready_rx) = mpsc::channel();
        let thread = {
            let sink = sink.clone();
            thread::Builder::new()
                .name("psalm-alsa".into())
                .spawn(move || run(device, rx, shared, sink, ready_tx))
                .map_err(|e| Error::PipeWire(format!("cannot start the audio thread: {e}")))?
        };
        match ready_rx.recv_timeout(Duration::from_secs(10)) {
            Ok(()) => Ok(Started { sink, thread }),
            Err(_) => Err(Error::PipeWire("the ALSA output did not start".into())),
        }
    }
}

fn run(device: String, rx: mpsc::Receiver<Command>, shared: Arc<Shared>, sink: CommandSink, ready: mpsc::Sender<()>) {
    let tick = Duration::from_millis(50);
    let core = Core::new(Box::new(AlsaFactory { device }), shared, sink);
    let _ = ready.send(());
    let mut last = Instant::now();
    loop {
        match rx.recv_timeout(tick) {
            Ok(Command::Shutdown) => break,
            Ok(cmd) => core.handle(cmd),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
        if last.elapsed() >= tick {
            core.tick();
            last = Instant::now();
        }
    }
    core.shutdown();
}

struct AlsaFactory {
    device: String,
}

/// What the stream object and its writer thread share.
struct Control {
    active: AtomicBool,
    stop: AtomicBool,
    flush: AtomicBool,
    volume: AtomicU32,
}

struct AlsaStream {
    control: Arc<Control>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl OutStream for AlsaStream {
    fn set_active(&self, active: bool) {
        self.control.active.store(active, Ordering::Release);
    }
    fn flush(&self) {
        self.control.flush.store(true, Ordering::Release);
    }
    fn set_volume(&self, volume: f32) {
        self.control.volume.store(volume.clamp(0.0, 1.0).to_bits(), Ordering::Release);
    }
    fn disconnect(&self) {
        self.control.stop.store(true, Ordering::Release);
    }
}

impl Drop for AlsaStream {
    fn drop(&mut self) {
        self.control.stop.store(true, Ordering::Release);
        if let Some(t) = self.thread.lock().ok().and_then(|mut t| t.take()) {
            let _ = t.join();
        }
    }
}

/// Opens `device` for interleaved f32 at `rate` and `channels`. Fails if the device cannot take that exactly (a `hw:`
/// device without conversion, for example), because playing at another rate would play at the wrong speed.
fn open_pcm(device: &str, rate: u32, channels: u32) -> Result<PCM, String> {
    let pcm = PCM::new(device, Direction::Playback, false).map_err(|e| format!("{device}: {e}"))?;
    {
        let hw = HwParams::any(&pcm).map_err(|e| e.to_string())?;
        hw.set_access(Access::RWInterleaved).map_err(|e| format!("access: {e}"))?;
        hw.set_format(Format::float()).map_err(|e| format!("format f32: {e}"))?;
        hw.set_channels(channels).map_err(|e| format!("{channels} channels: {e}"))?;
        hw.set_rate_resample(true).map_err(|e| e.to_string())?;
        hw.set_rate(rate, ValueOr::Nearest).map_err(|e| format!("{rate} Hz: {e}"))?;
        hw.set_buffer_time_near(BUFFER_US, ValueOr::Nearest).map_err(|e| format!("buffer: {e}"))?;
        hw.set_period_time_near(PERIOD_US, ValueOr::Nearest).map_err(|e| format!("period: {e}"))?;
        pcm.hw_params(&hw).map_err(|e| format!("{device}: {e}"))?;
    }
    let got = pcm.hw_params_current().and_then(|h| h.get_rate()).map_err(|e| e.to_string())?;
    if got != rate {
        return Err(format!("{device} plays {got} Hz instead of {rate} Hz; use a plug device such as `default`"));
    }
    Ok(pcm)
}

impl StreamFactory for AlsaFactory {
    fn open(&self, spec: StreamSpec, mut process: ProcessFn) -> Result<Box<dyn OutStream>, Error> {
        let control = Arc::new(Control {
            active: AtomicBool::new(spec.active),
            stop: AtomicBool::new(false),
            flush: AtomicBool::new(false),
            volume: AtomicU32::new(spec.volume.unwrap_or(1.0).clamp(0.0, 1.0).to_bits()),
        });
        let (device, rate, channels) = (self.device.clone(), spec.rate, spec.channels);
        let drained = spec.drained.clone();
        let (opened_tx, opened_rx) = mpsc::channel::<Result<(), String>>();
        let thread = {
            let control = control.clone();
            thread::Builder::new()
                .name("psalm-alsa-writer".into())
                .spawn(move || {
                    // The PCM lives on this thread only.
                    let pcm = match open_pcm(&device, rate, channels) {
                        Ok(p) => {
                            let _ = opened_tx.send(Ok(()));
                            p
                        }
                        Err(e) => {
                            let _ = opened_tx.send(Err(e));
                            return;
                        }
                    };
                    write_loop(&pcm, &control, &drained, channels as usize, &mut process);
                    let _ = pcm.drop();
                })
                .map_err(|e| Error::PipeWire(format!("cannot start the ALSA writer: {e}")))?
        };
        match opened_rx.recv_timeout(Duration::from_secs(10)) {
            Ok(Ok(())) => Ok(Box::new(AlsaStream { control, thread: Mutex::new(Some(thread)) })),
            Ok(Err(e)) => {
                let _ = thread.join();
                Err(Error::PipeWire(format!("alsa: {e}")))
            }
            Err(_) => Err(Error::PipeWire("alsa: the device did not open".into())),
        }
    }
}

fn write_loop(pcm: &PCM, control: &Control, drained: &AtomicBool, channels: usize, process: &mut ProcessFn) {
    let io = match pcm.io_f32() {
        Ok(io) => io,
        Err(e) => {
            eprintln!("psalm-audio: alsa: {e}");
            return;
        }
    };
    let mut buffer = vec![0.0f32; PERIOD_FRAMES * channels];
    let mut was_active = true;
    while !control.stop.load(Ordering::Acquire) {
        if control.flush.swap(false, Ordering::AcqRel) {
            // Plays out what the device holds, then reports it.
            let _ = pcm.drain();
            drained.store(true, Ordering::Release);
            let _ = pcm.prepare();
        }
        if !control.active.load(Ordering::Acquire) {
            if was_active {
                let _ = pcm.drop();
                was_active = false;
            }
            thread::sleep(Duration::from_millis(5));
            continue;
        }
        if !was_active {
            let _ = pcm.prepare();
            was_active = true;
        }
        let produced = process(&mut buffer);
        if produced.frames == 0 {
            thread::sleep(Duration::from_millis(2));
            continue;
        }
        let samples = &mut buffer[..produced.frames * channels];
        let volume = f32::from_bits(control.volume.load(Ordering::Acquire));
        if volume < 1.0 {
            for s in samples.iter_mut() {
                *s *= volume;
            }
        }
        let mut written = 0;
        while written < produced.frames && !control.stop.load(Ordering::Acquire) {
            match io.writei(&samples[written * channels..]) {
                Ok(n) => written += n,
                Err(e) => {
                    // An underrun (EPIPE) or a suspended device: recover and go on.
                    if let Err(e) = pcm.try_recover(e, true) {
                        eprintln!("psalm-audio: alsa: {e}");
                        thread::sleep(Duration::from_millis(100));
                        break;
                    }
                }
            }
        }
    }
}
