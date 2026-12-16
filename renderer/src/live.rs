// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! A live PCM stream from a sender (AirPlay, Bluetooth) into the engine the UPnP renderer uses.
//!
//! - The stream takes the engine over when its first samples arrive ([`Player::take_over`]); UPnP then shows STOPPED.
//!   A UPnP Play takes it back: the stream drops its audio until the sender flushes (pause, skip) and starts again.
//! - The sender's side must not wait: [`LiveStream::push`] hands the samples through a bounded queue to a writer
//!   thread that feeds the engine. If the engine stalls, the queue is full and chunks are dropped, not the sender held.
//! - Dropping the [`LiveStream`] ends the stream: what was queued is still played, then the engine is `Ended`.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::thread;
use std::time::Duration;

use crate::player::Player;

enum Msg {
    Pcm(Vec<u8>),
    Flush,
}

/// One live stream of 16-bit little-endian interleaved PCM.
pub struct LiveStream {
    tx: SyncSender<Msg>,
}

impl LiveStream {
    /// Starts the writer thread. `queue` is the number of chunks the queue holds; `media_name` is what the engine
    /// shows as the track.
    pub fn start(player: Arc<Player>, rate: u32, channels: u16, queue: usize, media_name: &str) -> LiveStream {
        let (tx, rx) = sync_channel(queue);
        let name = media_name.to_owned();
        let _ = thread::Builder::new()
            .name("live-writer".into())
            .spawn(move || Writer { player, rate, channels, name, epoch: None, lost: false }.run(rx));
        LiveStream { tx }
    }

    /// Queues a chunk of PCM; never waits. `false` if it was dropped (queue full).
    pub fn push(&self, pcm: Vec<u8>) -> bool {
        match self.tx.try_send(Msg::Pcm(pcm)) {
            Ok(()) => true,
            Err(TrySendError::Full(_)) | Err(TrySendError::Disconnected(_)) => false,
        }
    }

    /// The sender jumped (pause, skip): the engine stops, the next samples start a new stream.
    pub fn flush(&self) {
        let _ = self.tx.try_send(Msg::Flush);
    }
}

/// Feeds the engine from the queue of one stream; ends the stream when the [`LiveStream`] is dropped.
struct Writer {
    player: Arc<Player>,
    rate: u32,
    channels: u16,
    name: String,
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
                if engine.load_stream(true, &self.name).is_err() {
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
pub fn wav_header(rate: u32, channels: u16) -> Vec<u8> {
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

    #[test]
    fn the_wav_header_follows_the_format() {
        let h = wav_header(48_000, 2);
        assert_eq!(h.len(), 44);
        assert_eq!(u32::from_le_bytes(h[24..28].try_into().unwrap()), 48_000);
        assert_eq!(u32::from_le_bytes(h[28..32].try_into().unwrap()), 192_000);
    }
}
