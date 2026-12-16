// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! What arrives over RTP: the stream the ANNOUNCE describes (codec, key), the decoding of one packet to 16-bit PCM, and
//! the jitter buffer that puts the packets in order and asks for the missing ones.

use std::collections::BTreeMap;

use symphonia::core::codecs::audio::well_known::CODEC_ID_ALAC;
use symphonia::core::codecs::audio::{AudioCodecParameters, AudioDecoder, AudioDecoderOptions};
use symphonia::core::packet::Packet;
use symphonia::core::units::{Duration as Dur, Timestamp};

use super::crypto::{self, Decryptor};

/// AirPlay 1 always sends 44.1 kHz, 16 bit, stereo.
pub const RATE: u32 = 44_100;
pub const CHANNELS: u16 = 2;
/// Frames per packet unless the fmtp says otherwise.
pub const FRAMES_PER_PACKET: u32 = 352;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Codec {
    /// Apple Lossless with the parameters of the `fmtp` line (frame length, version, bit depth, pb, mb, kb, channels,
    /// max run, max frame bytes, average bit rate, sample rate).
    Alac([u32; 11]),
    /// Uncompressed big-endian 16-bit PCM.
    L16,
}

/// The stream of an ANNOUNCE.
#[derive(Clone)]
pub struct StreamInfo {
    pub codec: Codec,
    pub key: Option<([u8; 16], [u8; 16])>,
    pub frames_per_packet: u32,
}

impl std::fmt::Debug for StreamInfo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StreamInfo").field("codec", &self.codec).field("encrypted", &self.key.is_some()).finish()
    }
}

/// Reads the SDP of an ANNOUNCE.
pub fn parse_announce(sdp: &str) -> Result<StreamInfo, String> {
    let (mut rtpmap, mut fmtp, mut aeskey, mut aesiv) = (None, None, None, None);
    for line in sdp.lines().map(str::trim) {
        if let Some(v) = line.strip_prefix("a=rtpmap:") {
            rtpmap = Some(v.to_owned());
        } else if let Some(v) = line.strip_prefix("a=fmtp:") {
            fmtp = Some(v.to_owned());
        } else if let Some(v) = line.strip_prefix("a=rsaaeskey:") {
            aeskey = Some(v.to_owned());
        } else if let Some(v) = line.strip_prefix("a=aesiv:") {
            aesiv = Some(v.to_owned());
        }
    }
    let rtpmap = rtpmap.ok_or("no rtpmap")?;
    let codec = if rtpmap.contains("AppleLossless") {
        let fmtp = fmtp.ok_or("ALAC without fmtp")?;
        let values: Vec<u32> = fmtp.split_whitespace().skip(1).filter_map(|v| v.parse().ok()).collect();
        let values: [u32; 11] = values.try_into().map_err(|_| format!("fmtp has not 11 values: {fmtp}"))?;
        if values[2] != 16 || values[6] != u32::from(CHANNELS) || values[10] != RATE {
            return Err(format!("only 16-bit stereo at 44.1 kHz: {fmtp}"));
        }
        Codec::Alac(values)
    } else if rtpmap.contains("L16/44100/2") {
        Codec::L16
    } else {
        return Err(format!("codec not supported: {rtpmap}"));
    };
    let key = match (aeskey, aesiv) {
        (Some(k), Some(iv)) => {
            let key = crypto::unwrap_aes_key(&k).ok_or("the rsaaeskey does not unwrap")?;
            let iv: [u8; 16] = crypto::base64_decode(&iv).and_then(|v| v.try_into().ok()).ok_or("bad aesiv")?;
            Some((key, iv))
        }
        (None, None) => None,
        _ => return Err("rsaaeskey without aesiv or the other way round".into()),
    };
    let frames_per_packet = match &codec {
        Codec::Alac(v) => v[0],
        Codec::L16 => FRAMES_PER_PACKET,
    };
    Ok(StreamInfo { codec, key, frames_per_packet })
}

/// Turns the payload of one audio packet into interleaved 16-bit samples.
pub struct Decoder {
    decrypt: Option<Decryptor>,
    alac: Option<Box<dyn AudioDecoder>>,
    scratch: Vec<u8>,
}

impl Decoder {
    pub fn new(info: &StreamInfo) -> Result<Decoder, String> {
        let alac = match &info.codec {
            Codec::Alac(v) => {
                // The ALAC magic cookie (ALACSpecificConfig) from the fmtp values.
                let mut cookie = Vec::with_capacity(24);
                cookie.extend_from_slice(&v[0].to_be_bytes());
                cookie.extend_from_slice(&[v[1] as u8, v[2] as u8, v[3] as u8, v[4] as u8, v[5] as u8, v[6] as u8]);
                cookie.extend_from_slice(&(v[7] as u16).to_be_bytes());
                cookie.extend_from_slice(&v[8].to_be_bytes());
                cookie.extend_from_slice(&v[9].to_be_bytes());
                cookie.extend_from_slice(&v[10].to_be_bytes());
                let mut params = AudioCodecParameters::new();
                params.for_codec(CODEC_ID_ALAC).with_extra_data(cookie.into_boxed_slice());
                Some(
                    symphonia::default::get_codecs()
                        .make_audio_decoder(&params, &AudioDecoderOptions::default())
                        .map_err(|e| format!("ALAC: {e}"))?,
                )
            }
            Codec::L16 => None,
        };
        Ok(Decoder { decrypt: info.key.map(|(k, iv)| Decryptor::new(&k, &iv)), alac, scratch: Vec::new() })
    }

    /// Appends the samples of `payload` to `out`; `false` if the packet could not be decoded.
    pub fn decode(&mut self, payload: &[u8], out: &mut Vec<i16>) -> bool {
        self.scratch.clear();
        self.scratch.extend_from_slice(payload);
        if let Some(d) = &self.decrypt {
            d.decrypt(&mut self.scratch);
        }
        match &mut self.alac {
            None => {
                out.extend(self.scratch.as_chunks::<2>().0.iter().map(|b| i16::from_be_bytes(*b)));
                true
            }
            Some(alac) => {
                let packet = Packet::new(0, Timestamp::new(0), Dur::new(0), self.scratch.as_slice());
                match alac.decode(&packet) {
                    Ok(buf) => {
                        let start = out.len();
                        out.resize(start + buf.samples_interleaved(), 0);
                        buf.copy_to_slice_interleaved(&mut out[start..]);
                        true
                    }
                    Err(_) => false,
                }
            }
        }
    }
}

/// A sequence number of RTP (16 bit, wraps) made into a counter that keeps growing.
#[derive(Default)]
pub struct Unwrap {
    last: Option<u64>,
}

impl Unwrap {
    pub fn extend(&mut self, seq: u16) -> u64 {
        let value = match self.last {
            None => u64::from(seq) + 0x1_0000,
            Some(last) => {
                let base = last & !0xffff;
                let candidates = [base.wrapping_sub(0x1_0000), base, base + 0x1_0000].map(|b| b + u64::from(seq));
                candidates.into_iter().min_by_key(|c| c.abs_diff(last)).expect("three candidates")
            }
        };
        if self.last.is_none_or(|l| value > l) {
            self.last = Some(value);
        }
        value
    }
}

/// What the jitter buffer hands out.
#[derive(Debug, PartialEq, Eq)]
pub enum Out {
    /// The samples of the next packet in order.
    Audio(Vec<i16>),
    /// A packet that never came: silence of one packet's length.
    Lost,
}

/// Puts the packets in order. A missing packet is asked for again once; if it has not come when `patience` later packets
/// are waiting, it is given up as lost.
pub struct Jitter {
    next: Option<u64>,
    waiting: BTreeMap<u64, Vec<i16>>,
    patience: usize,
    asked: Option<u64>,
}

impl Jitter {
    pub fn new(patience: usize) -> Jitter {
        Jitter { next: None, waiting: BTreeMap::new(), patience, asked: None }
    }

    /// Starts again (after a FLUSH): the next packet that arrives is the first.
    pub fn reset(&mut self) {
        self.next = None;
        self.waiting.clear();
        self.asked = None;
    }

    pub fn put(&mut self, seq: u64, samples: Vec<i16>) {
        let next = *self.next.get_or_insert(seq);
        if seq >= next {
            self.waiting.insert(seq, samples);
        }
    }

    /// The range `(first, count)` to ask the sender for again, once per gap.
    pub fn missing(&mut self) -> Option<(u64, u64)> {
        let next = self.next?;
        let (&first_waiting, _) = self.waiting.first_key_value()?;
        if first_waiting <= next || self.asked.is_some_and(|a| a >= next) {
            return None;
        }
        self.asked = Some(first_waiting - 1);
        Some((next, first_waiting - next))
    }

    /// The next packet in order, a lost one, or nothing yet.
    pub fn take(&mut self) -> Option<Out> {
        let next = self.next?;
        if let Some(samples) = self.waiting.remove(&next) {
            self.next = Some(next + 1);
            return Some(Out::Audio(samples));
        }
        if self.waiting.len() > self.patience {
            self.next = Some(next + 1);
            return Some(Out::Lost);
        }
        None
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD;

    /// An ALAC frame that carries its samples uncompressed (the escape flag): what a sender sends for audio it cannot
    /// compress. Enough to check the decoder and everything before it without an ALAC encoder.
    pub fn alac_escape_frame(samples: &[i16]) -> Vec<u8> {
        let mut bits = BitWriter::default();
        bits.put(1, 3); // CPE: a channel pair
        bits.put(0, 4); // element instance
        bits.put(0, 12); // unused
        bits.put(1, 1); // the size follows (a partial frame)
        bits.put(0, 2); // no shifted bytes
        bits.put(1, 1); // escape: uncompressed
        bits.put((samples.len() / 2) as u32, 32);
        for s in samples {
            bits.put(*s as u16 as u32, 16);
        }
        bits.put(7, 3); // END
        bits.finish()
    }

    #[derive(Default)]
    struct BitWriter {
        bytes: Vec<u8>,
        acc: u64,
        n: u32,
    }

    impl BitWriter {
        fn put(&mut self, value: u32, bits: u32) {
            self.acc = (self.acc << bits) | u64::from(value) & ((1u64 << bits) - 1);
            self.n += bits;
            while self.n >= 8 {
                self.n -= 8;
                self.bytes.push((self.acc >> self.n) as u8);
            }
        }
        fn finish(mut self) -> Vec<u8> {
            if self.n > 0 {
                self.bytes.push((self.acc << (8 - self.n)) as u8);
            }
            self.bytes
        }
    }

    pub const FMTP: &str = "96 352 0 16 40 10 14 2 255 0 0 44100";

    pub fn announce(aes: &[u8; 16], iv: &[u8; 16]) -> String {
        format!(
            "v=0\r\no=iTunes 1 0 IN IP4 192.168.24.30\r\ns=iTunes\r\nc=IN IP4 192.168.24.30\r\nt=0 0\r\n\
             m=audio 0 RTP/AVP 96\r\na=rtpmap:96 AppleLossless\r\na=fmtp:{FMTP}\r\n\
             a=rsaaeskey:{}\r\na=aesiv:{}\r\na=min-latency:11025\r\n",
            super::super::crypto::tests::wrap_aes_key(aes),
            STANDARD.encode(iv)
        )
    }

    #[test]
    fn an_announce_with_alac_and_a_key() {
        let info = parse_announce(&announce(b"0123456789abcdef", &[1; 16])).unwrap();
        assert_eq!(info.codec, Codec::Alac([352, 0, 16, 40, 10, 14, 2, 255, 0, 0, 44100]));
        assert_eq!(info.key, Some((*b"0123456789abcdef", [1; 16])));
        assert_eq!(info.frames_per_packet, 352);
        assert!(parse_announce("a=rtpmap:96 mpeg4-generic/44100/2\r\n").is_err());
        assert_eq!(parse_announce("a=rtpmap:96 L16/44100/2\r\n").unwrap().codec, Codec::L16);
    }

    #[test]
    fn an_encrypted_alac_packet_decodes() {
        let (aes, iv) = (*b"fedcba9876543210", [3u8; 16]);
        let info = parse_announce(&announce(&aes, &iv)).unwrap();
        let samples: Vec<i16> = (0..352 * 2).map(|i| ((i as f32 * 0.05).sin() * 12000.0) as i16).collect();
        let mut payload = alac_escape_frame(&samples);
        super::super::crypto::tests::encrypt(&aes, &iv, &mut payload);
        let mut decoder = Decoder::new(&info).unwrap();
        let mut out = Vec::new();
        assert!(decoder.decode(&payload, &mut out));
        assert_eq!(out, samples);
    }

    #[test]
    fn sequence_numbers_keep_growing_across_the_wrap() {
        let mut u = Unwrap::default();
        let a = u.extend(65534);
        assert_eq!(u.extend(65535), a + 1);
        assert_eq!(u.extend(0), a + 2);
        assert_eq!(u.extend(1), a + 3);
        assert_eq!(u.extend(65535), a + 1, "a late packet from before the wrap");
    }

    #[test]
    fn the_jitter_buffer_orders_asks_and_gives_up() {
        let mut j = Jitter::new(3);
        j.put(10, vec![10]);
        assert_eq!(j.take(), Some(Out::Audio(vec![10])));
        j.put(12, vec![12]);
        j.put(13, vec![13]);
        assert_eq!(j.take(), None, "11 is still awaited");
        assert_eq!(j.missing(), Some((11, 1)));
        assert_eq!(j.missing(), None, "asked once");
        j.put(11, vec![11]);
        for n in 11..=13 {
            assert_eq!(j.take(), Some(Out::Audio(vec![n])));
        }
        j.put(15, vec![15]);
        j.put(16, vec![16]);
        j.put(17, vec![17]);
        assert_eq!(j.take(), None);
        j.put(18, vec![18]);
        assert_eq!(j.take(), Some(Out::Lost), "14 is given up");
        assert_eq!(j.take(), Some(Out::Audio(vec![15])));
        j.put(9, vec![9]);
        assert_eq!(j.take(), Some(Out::Audio(vec![16])), "a packet from the past is dropped");
    }
}
