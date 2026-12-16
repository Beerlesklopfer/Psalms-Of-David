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

`src/airplay/`: AirPlay 1 (RAOP), what iOS still offers every AirPlay speaker.

- mDNS announces `<device id>@<name>._raop._tcp` on port 5000 (`--airplay-port`); the device id comes from the UDN, so it
  stays as long as the UDN does.
- RTSP: OPTIONS answers the `Apple-Challenge`, ANNOUNCE brings the codec (ALAC or L16, 44.1 kHz stereo 16 bit) and the
  AES key wrapped with RSA-OAEP, SETUP opens the audio, control and timing UDP ports, SET_PARAMETER sets the volume
  (dB to percent as amplitude), FLUSH clears, TEARDOWN ends.
- The audio packets are decrypted (AES-128-CBC, IV reset per packet, the tail plain), decoded with symphonia's ALAC
  decoder (magic cookie from the fmtp), put in order by a jitter buffer that asks once for a missing packet on the control
  port and plays silence for it after about 0.4 s, and pushed as a live WAV stream into the engine.
- One engine for both: an AirPlay stream takes the player over (UPnP shows STOPPED); a UPnP Play takes it back, and the
  AirPlay session drops its audio until the sender flushes. The volume is shared.
- The sender's clock is not followed: the engine plays at its own pace behind its buffer (about two seconds, which is
  what a sender expects). Fine for music, not for lip sync.

The RSA key is the private key of the AirPort Express, read out of its firmware long ago and carried by every free
AirPlay receiver (here taken from shairport-sync, `src/airplay/airport-express.pem`); without it no sender plays to a
receiver.

Tested: `airplay::tests::an_airplay_sender_plays_through_to_the_engine` is a sender in the test (challenge checked against
the public key, encrypted ALAC, one packet held back and resent on request, every sample out of the engine in order).
On the box a sender script played a 440 Hz sine; the DSO saw it at the output at the level the mixer setting predicts.

## Not yet

- **Streaming while fetching.** A song is there in well under a second on the LAN, an audiobook part of 500 MB is not:
  start playing from the first bytes, seek by HTTP Range.
- **Internet radio** (endless streams) through `Engine::load_stream`.
- **AirPlay 2** (multi-room, pairing, PTP timing) and AirPlay metadata (title, cover, progress).
- Google Cast is not possible: a Cast receiver needs a device certificate from Google. Android phones reach the box with
  any UPnP app (BubbleUPnP, the Psalms app).
