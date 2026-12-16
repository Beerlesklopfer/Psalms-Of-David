<!--
SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
SPDX-License-Identifier: AGPL-3.0-or-later
-->
# psalm-renderer: phones play on the Abraham Box

The Abraham Box should play what a phone sends it, from Android and from iOS, without an app of ours on the phone.
`renderer/` does it in one binary on one player: a UPnP/DLNA MediaRenderer (Android, any control point), an AirPlay 1
receiver (iPhone, iPad, Mac: the AirPlay menu, no app) and, on Linux with BlueZ, a Bluetooth speaker (A2DP sink: any
phone, paired like a speaker).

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
psalm-renderer [--name <name>] [--ip <address>] [--port <port>] [--cache <folder>] [--target <sink>] [--alsa <device>] [--udn-file <file>] [--airplay-port <port>] [--no-airplay] [--no-bluetooth] [--null]
```

Features: `pipewire` (default) for the desktop, `alsa` for the box, `a2dp` for the Bluetooth sink (Linux only, needs
libdbus; off by default, on for the box: `--no-default-features --features alsa,a2dp`). Built with `--no-default-features --features alsa` it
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

## Bluetooth (A2DP sink)

`src/a2dp.rs` (feature `a2dp`, Linux only) makes the renderer a Bluetooth speaker through BlueZ. There is no ready A2DP
sink crate; BlueZ does the protocol (pairing, AVDTP, AVRCP), we only talk to its D-Bus API with the `dbus` crate (the one
`bluer` is built on) and decode SBC with [bt-classic-sbc](https://crates.io/crates/bt-classic-sbc) (MIT/Apache-2.0,
pure Rust, pinned; bit-exact against FFmpeg's SBC decoder). `bluer` itself is not used: its agent derives the IO
capability from the callbacks it has, so a Just Works agent (`NoInputNoOutput`) that still authorizes A2DP cannot be
built with it, and it has no media endpoints.

- At start (and whenever bluetoothd comes back; it retries every 5 s) the first adapter is powered. Discoverable and
  pairable are not touched: that is the device's policy (BlueZ's `main.conf`, a desktop's settings; on the box a button
  opens pairing for two minutes). An agent (`NoInputNoOutput`) lets phones pair without a PIN (Just Works) and authorizes A2DP,
  AVRCP, AVDTP and AVCTP on every connection; other services (HID, PAN, OBEX) are refused, no device is marked trusted.
  The name is BlueZ's (on the box the pretty hostname, "Abraham Box").
- A `MediaEndpoint1` for the A2DP sink (`0000110b-…`) with SBC: 44.1 and 48 kHz, every channel mode, block length and
  allocation, 4 and 8 subbands, bitpool 2–53. `SelectConfiguration` prefers 48 kHz, joint stereo, 16 blocks, 8 subbands,
  loudness and the highest common bitpool (a phone's bitpool above 53 is cut to 53).
- When the phone starts the stream the transport becomes `pending`; the renderer calls `TryAcquire` and reads the
  socket: RTP (header, CSRCs, extension and padding skipped), the SBC payload header (frame count; fragmented frames are
  dropped), then the frames. The PCM goes as a live stream into the engine, like AirPlay (`src/live.rs`, shared with
  `airplay.rs`: bounded queue, writer thread, take-over, UPnP taking the engine back). Pause on the phone makes the
  transport `idle`: the stream ends. A new format (rate, channels) starts a new stream.
- Volume: when the phone uses AVRCP absolute volume, the transport's `Volume` (0–127) sets the player volume on a cubic
  curve, as PipeWire maps it (64 → 13 %, 101 → 50 %). Phones without it scale the samples themselves.
- `--no-bluetooth` switches it off.

The box needs BlueZ with `bluetoothd`, the BCM43430A1 firmware patch and `/var/lib/bluetooth` on the data partition
(the BSP does that); the renderer runs as root and talks to the system bus.

Tested: `a2dp::tests` without hardware: RTP and SBC payload parsing, the capability check and configuration choice,
the volume curve, the authorized services, an encoded sine decoded again (SNR > 40 dB), and the whole path from RTP
packets to the null output (every decoded sample in order, broken packets skipped, UPnP taking the engine back). Not yet
tested with a phone on the box.

## Not yet

- **Streaming while fetching.** A song is there in well under a second on the LAN, an audiobook part of 500 MB is not:
  start playing from the first bytes, seek by HTTP Range.
- **Internet radio** (endless streams) through `Engine::load_stream`.
- **AirPlay 2** (shairplay feature `ap2`: pairing, buffered AAC) and the metadata shairplay hands over (title, cover,
  progress) for the app.
- Google Cast is not possible: a Cast receiver needs a device certificate from Google. Android phones reach the box with
  any UPnP app (BubbleUPnP, the Psalms app).
