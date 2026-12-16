// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The cryptography of AirPlay 1 (RAOP).
//!
//! A sender encrypts the audio with AES-128-CBC. It sends the AES key wrapped with the RSA public key of the AirPort
//! Express (RSA-OAEP, SHA-1) in the ANNOUNCE, and checks the receiver with an `Apple-Challenge`, which the receiver
//! signs with the matching private key (PKCS#1 v1.5 type 1 padding, no digest). Every free AirPlay receiver carries that
//! key, which was read out of the AirPort Express firmware long ago (`airport-express.pem`, here taken from
//! shairport-sync); without it no sender plays to the receiver.

use aes::Aes128;
use aes::cipher::{BlockDecrypt, KeyInit, generic_array::GenericArray};
use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD};
use rsa::pkcs1::DecodeRsaPrivateKey;
use rsa::{Oaep, Pkcs1v15Sign, RsaPrivateKey};
use std::net::IpAddr;
use std::sync::OnceLock;

const KEY_PEM: &str = include_str!("airport-express.pem");

fn key() -> &'static RsaPrivateKey {
    static KEY: OnceLock<RsaPrivateKey> = OnceLock::new();
    KEY.get_or_init(|| RsaPrivateKey::from_pkcs1_pem(KEY_PEM).expect("the AirPort Express key parses"))
}

/// Base64 as senders write it: padding may be missing, whitespace may surround it.
pub fn base64_decode(text: &str) -> Option<Vec<u8>> {
    let text: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let trimmed = text.trim_end_matches('=');
    STANDARD_NO_PAD.decode(trimmed).ok()
}

/// The `Apple-Response` to an `Apple-Challenge`: the challenge, the receiver's address on that connection and its
/// device id (the six bytes before the `@` of its name), at least 32 bytes, signed; base64 without padding.
pub fn apple_response(challenge: &str, local: IpAddr, device_id: &[u8; 6]) -> Option<String> {
    let challenge = base64_decode(challenge)?;
    if challenge.len() > 16 {
        return None;
    }
    let mut buf = challenge;
    match local {
        IpAddr::V4(a) => buf.extend_from_slice(&a.octets()),
        IpAddr::V6(a) => match a.to_ipv4_mapped() {
            Some(v4) => buf.extend_from_slice(&v4.octets()),
            None => buf.extend_from_slice(&a.octets()),
        },
    }
    buf.extend_from_slice(device_id);
    if buf.len() < 32 {
        buf.resize(32, 0);
    }
    let signature = key().sign(Pkcs1v15Sign::new_unprefixed(), &buf).ok()?;
    Some(STANDARD.encode(signature).trim_end_matches('=').to_owned())
}

/// The AES key from the `rsaaeskey` of an ANNOUNCE.
pub fn unwrap_aes_key(rsaaeskey: &str) -> Option<[u8; 16]> {
    let wrapped = base64_decode(rsaaeskey)?;
    let key = key().decrypt(Oaep::new::<sha1::Sha1>(), &wrapped).ok()?;
    key.try_into().ok()
}

/// Decrypts one audio packet in place: AES-128-CBC from the session's IV for every packet, over the whole 16-byte
/// blocks; the rest at the end is not encrypted.
pub struct Decryptor {
    cipher: Aes128,
    iv: [u8; 16],
}

impl Decryptor {
    pub fn new(key: &[u8; 16], iv: &[u8; 16]) -> Decryptor {
        Decryptor { cipher: Aes128::new(GenericArray::from_slice(key)), iv: *iv }
    }

    pub fn decrypt(&self, data: &mut [u8]) {
        let mut previous = self.iv;
        let whole = data.len() & !0xf;
        for block in data[..whole].as_chunks_mut::<16>().0 {
            let cipher_text = *block;
            let b = GenericArray::from_mut_slice(block);
            self.cipher.decrypt_block(b);
            for (x, p) in block.iter_mut().zip(previous) {
                *x ^= p;
            }
            previous = cipher_text;
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use aes::cipher::BlockEncrypt;
    use rsa::traits::PublicKeyParts;
    use rsa::{BigUint, RsaPublicKey};

    pub fn public() -> RsaPublicKey {
        key().to_public_key()
    }

    /// What a sender does with the AES key.
    pub fn wrap_aes_key(aes: &[u8; 16]) -> String {
        let mut rng = rand_core::OsRng;
        STANDARD.encode(public().encrypt(&mut rng, Oaep::new::<sha1::Sha1>(), aes).unwrap())
    }

    /// What a sender does with an audio packet.
    pub fn encrypt(key: &[u8; 16], iv: &[u8; 16], data: &mut [u8]) {
        let cipher = Aes128::new(GenericArray::from_slice(key));
        let mut previous = *iv;
        let whole = data.len() & !0xf;
        for block in data[..whole].as_chunks_mut::<16>().0 {
            for (x, p) in block.iter_mut().zip(previous) {
                *x ^= p;
            }
            cipher.encrypt_block(GenericArray::from_mut_slice(block));
            previous.copy_from_slice(block);
        }
    }

    #[test]
    fn the_key_is_the_airport_express_key() {
        let public = public();
        assert_eq!(public.n().bits(), 2048);
        assert_eq!(public.e(), &BigUint::from(65537u32));
    }

    #[test]
    fn the_challenge_response_verifies_with_the_public_key() {
        let challenge = STANDARD.encode([7u8; 16]);
        let ip: IpAddr = "192.168.24.22".parse().unwrap();
        let id = [0x02, 0x11, 0x22, 0x33, 0x44, 0x55];
        let response = apple_response(&challenge, ip, &id).unwrap();
        assert!(!response.contains('='));
        let signature = base64_decode(&response).unwrap();
        let mut expected = vec![7u8; 16];
        expected.extend_from_slice(&[192, 168, 24, 22]);
        expected.extend_from_slice(&id);
        expected.resize(32, 0);
        public().verify(Pkcs1v15Sign::new_unprefixed(), &expected, &signature).unwrap();
    }

    #[test]
    fn the_aes_key_unwraps_and_packets_decrypt() {
        let aes = *b"0123456789abcdef";
        assert_eq!(unwrap_aes_key(&wrap_aes_key(&aes)), Some(aes));
        let iv = [9u8; 16];
        let plain: Vec<u8> = (0..100u8).collect();
        let mut data = plain.clone();
        encrypt(&aes, &iv, &mut data);
        assert_ne!(data[..96], plain[..96]);
        assert_eq!(data[96..], plain[96..], "the tail is not encrypted");
        Decryptor::new(&aes, &iv).decrypt(&mut data);
        assert_eq!(data, plain);
    }
}
