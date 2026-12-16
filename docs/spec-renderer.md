<!--
SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
SPDX-License-Identifier: AGPL-3.0-or-later
-->
# psalm-renderer: phones play on the Abraham Box

The Abraham Box should play what a phone sends it, from Android and from iOS, without an app of ours on the phone.
`renderer/` does both in one binary on one player: a UPnP/DLNA MediaRenderer (Android, any control point) and an
AirPlay 1 receiver (iPhone, iPad, Mac: the AirPlay menu, no app).

## What a phone sees

- **SSDP** on 239.255.255.250:1900: the renderer answers M-SEARCH for `ssdp:all`, `upnp:rootdevice`, its UDN, the
  device type `urn:schemas-upnp-org:device:MediaRenderer:1` and its three services, announces itself at start (three
  times) and every 10 minutes (`max-age=1800`), and sends `ssdp:byebye` when it stops.
- **Description** at `http://<ip>:49494/description.xml`, the SCPDs at `/<Service>/scpd.xml`.
- **AVTransport:1**: SetAVTransportURI, SetNextAVTransportURI, Play, Pause, Stop, Seek (REL_TIME, ABS_TIME, TRACK_NR 1),
  Next, Previous, GetTransportInfo, GetMediaInfo, GetPositionInfo, GetDeviceCapabilities, GetTransportSettings,
  GetCurrentTransportActions.
- **RenderingControl:1**: GetVolume, SetVolume (0–100), GetMute, SetMute, ListPresets, SelectPreset (FactoryDefaults).
- **ConnectionManager:1**: GetProtocolInfo (sink: every format psalm-audio decodes over `http-get`),
  GetCurrentConnectionIDs (`0`), GetCurrentConnectionInfo.
- **Eventing (GENA)**: SUBSCRIBE, renewal, UNSUBSCRIBE; `LastChange` of AVTransport and RenderingControl with the whole
  evented state after every change and as the initial event.

The UDN is a UUID v5 of the machine id and the name, so a phone recognises the box after a restart. On the box the
root file system (and `/etc/machine-id` with it) is replaced by every update, so there it is kept in a file on the data
partition instead (`--udn-file`, made once with a random UUID).

## How it plays

A URI is fetched into the cache folder and then loaded into the psalm-audio engine, so seek works for every format.
The next URI is fetched as soon as the phone sets it and queued with `Engine::enqueue_next`: the engine moves on without
a gap, the renderer then reports the next URI as the current one. Downloads that a newer URI replaced are abandoned.
Files of more than 2 GiB are refused.

Volume is the engine's stream volume (0–100 → 0.0–1.0); mute sets it to 0 and keeps the volume.

## Running it

```
psalm-renderer [--name <name>] [--ip <address>] [--port <port>] [--cache <folder>] [--target <sink>] [--alsa <device>] [--udn-file <file>] [--airplay-port <port>] [--no-airplay] [--null]
```

Features: `pipewire` (default) for the desktop, `alsa` for the box. Built with `--no-default-features --features alsa` it
plays through ALSA (`default`, or the device of `--alsa` or `PSALM_ALSA_DEVICE`); with both, `--alsa <device>` picks
ALSA.

Defaults: port 49494, the address of the multicast route, cache in `$XDG_RUNTIME_DIR/psalm-renderer`. On the box the
cache belongs on the data partition (`--cache /mnt/data/cache/renderer`): `/tmp` is in RAM there.

Tested on a PC with PipeWire and with the ALSA output: found by SSDP, plays an MP3 from a control point, position and volume are right.
`tests/control.rs` drives it over SOAP on the null output (no sound card): set URI, play, pause, seek, play to the
end, the gapless next URI, volume and mute, a failing fetch.

## AirPlay

`src/airplay.rs` is an adapter: the protocol is the [shairplay](https://crates.io/crates/shairplay) crate (LGPL-3.0, a
Rust reimplementation of juhovh/shairplay; mDNS, RTSP, decryption, ALAC, jitter buffer; Linux, Windows and macOS),
pinned to an exact version. We do not keep an AirPlay implementation of our own.

- shairplay runs on its own tokio runtime (two threads) next to the blocking renderer; RTSP on port 5000
  (`--airplay-port`), announced with a hardware address from the UDN, so it stays as long as the UDN does.
- A session's PCM (f32) becomes 16-bit and goes through a bounded queue to a writer thread, which feeds it as a live
  WAV stream into the engine. shairplay's audio thread never waits; if the engine stalls, packets are dropped.
- One engine for both: an AirPlay stream takes the player over (UPnP shows STOPPED); a UPnP Play takes it back, and the
  AirPlay session drops its audio until the sender flushes. A flush (pause, skip) stops the engine; the next samples
  start a new stream. The session ending ends the stream.
- The sender's volume slider sets the player volume, in software. No mixer of the system is touched.

Tested: `airplay::tests` drive the adapter on the null output (every sample out in order, flush, volume, UPnP taking the
engine back). On the box a sender script played a 440 Hz sine through shairplay; the DSO saw 442 Hz at −18.6 dBV at the
output (mixer 100 %, sender volume 0 dB).

## Not yet

- **Streaming while fetching.** A song is there in well under a second on the LAN, an audiobook part of 500 MB is not:
  start playing from the first bytes, seek by HTTP Range.
- **Internet radio** (endless streams) through `Engine::load_stream`.
- **AirPlay 2** (shairplay feature `ap2`: pairing, buffered AAC) and the metadata shairplay hands over (title, cover,
  progress) for the app.
- Google Cast is not possible: a Cast receiver needs a device certificate from Google. Android phones reach the box with
  any UPnP app (BubbleUPnP, the Psalms app).
