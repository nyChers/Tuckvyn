//! Known-answer tests for the shared crypto/checksum operations. Vectors were
//! generated independently with Python + OpenSSL (PBKDF2, AES, HMAC-SHA1).

use std::io::{Read, Write};

use tuckvyn_codec::CodecProvider;
use tuckvyn_core::EncryptionKind;

fn hex(s: &str) -> Vec<u8> {
    assert!(s.len() % 2 == 0);
    (0..s.len() / 2)
        .map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).unwrap())
        .collect()
}

fn hex10(s: &str) -> [u8; 10] {
    let v = hex(s);
    assert_eq!(v.len(), 10);
    let mut out = [0u8; 10];
    out.copy_from_slice(&v);
    out
}

fn providers() -> Vec<(&'static str, &'static dyn CodecProvider)> {
    vec![
        ("hp", tuckvyn_codec_hp::provider()),
        ("rust", tuckvyn_codec_rust::provider()),
    ]
}

#[test]
fn winzip_kdf_known_answers() {
    let salt: Vec<u8> = (0u8..16).collect();
    for (name, p) in providers() {
        let k128 = p
            .aes()
            .winzip_kdf(EncryptionKind::Aes128, b"password", &salt)
            .unwrap();
        assert_eq!(k128.key_len, 16, "{name}");
        assert_eq!(
            &k128.encryption_key[..16],
            &hex("0309e2fe4e0bdfe7d0fe4828d41c2344")[..],
            "{name} AES-128 encryption key"
        );
        assert_eq!(
            &k128.authentication_key[..16],
            &hex("16e2d9bfb61cdd8f643a11cfbfdfc119")[..],
            "{name} AES-128 auth key"
        );
        assert_eq!(k128.verifier, [0xe7, 0x8b], "{name} AES-128 verifier");

        let k256 = p
            .aes()
            .winzip_kdf(EncryptionKind::Aes256, b"password", &salt)
            .unwrap();
        assert_eq!(k256.key_len, 32, "{name}");
        assert_eq!(
            &k256.encryption_key[..32],
            &hex("0309e2fe4e0bdfe7d0fe4828d41c234416e2d9bfb61cdd8f643a11cfbfdfc119")[..],
            "{name} AES-256 encryption key"
        );
        assert_eq!(
            &k256.authentication_key[..32],
            &hex("e78b0eb3d9243415743b2fe4f5e67c6689bd2c3e512d0fda622dd7d1b0565b83")[..],
            "{name} AES-256 auth key"
        );
        assert_eq!(k256.verifier, [0x25, 0x6b], "{name} AES-256 verifier");
    }
}

const WINZIP_PLAINTEXT_LEN: usize = 129;
const WINZIP_KEY128: &str = "0309e2fe4e0bdfe7d0fe4828d41c2344";
const WINZIP_AUTH128: &str = "16e2d9bfb61cdd8f643a11cfbfdfc119";
const WINZIP_CT128: &str = "6d1f6770920636470d02f564f04d03d3e58217ee5ae8206faf0a59586b0cf2c39ffabe92496f74a24229a14583dedb2dcba7d028f76b068e53c20cde708e104e995ea61dadcf253b01aa55843a81e84ec385c4f3b7b34c0c0c5fda81348031e2db9b44e796ce92440455722be1a0b55338124b82b44d40cc1741cf099fa3516233";

fn winzip_plaintext() -> Vec<u8> {
    b"the quick brown fox jumps over the lazy dog".repeat(3)
}

#[test]
fn winzip_ctr_encrypt_decrypt_known_answer() {
    let plain = winzip_plaintext();
    assert_eq!(plain.len(), WINZIP_PLAINTEXT_LEN);
    let key = hex(WINZIP_KEY128);
    let expected = hex(WINZIP_CT128);
    assert_eq!(expected.len(), plain.len());
    for (name, p) in providers() {
        // Single-shot encryption.
        let mut enc = p
            .aes()
            .winzip_ctr_encryptor(EncryptionKind::Aes128, &key)
            .unwrap();
        enc.write_all(&plain).unwrap();
        enc.finish().unwrap();
        let mut ct = Vec::new();
        enc.read_to_end(&mut ct).unwrap();
        assert_eq!(ct, expected, "{name} AES-128 CTR ciphertext");

        // Chunked encryption with interleaved reads.
        let mut enc = p
            .aes()
            .winzip_ctr_encryptor(EncryptionKind::Aes128, &key)
            .unwrap();
        let mut ct2 = Vec::new();
        for chunk in plain.chunks(7) {
            enc.write_all(chunk).unwrap();
            let mut tmp = [0u8; 64];
            loop {
                match enc.read(&mut tmp) {
                    Ok(0) => break,
                    Ok(n) => ct2.extend_from_slice(&tmp[..n]),
                    Err(e) => panic!("{name} chunked encrypt read: {e}"),
                }
            }
        }
        enc.finish().unwrap();
        let mut tmp = [0u8; 64];
        loop {
            match enc.read(&mut tmp) {
                Ok(0) => break,
                Ok(n) => ct2.extend_from_slice(&tmp[..n]),
                Err(e) => panic!("{name} chunked encrypt drain: {e}"),
            }
        }
        assert_eq!(ct2, expected, "{name} chunked AES-128 CTR ciphertext");

        // Symmetric decryptor: ciphertext in, plaintext out.
        let mut dec = p
            .aes()
            .winzip_ctr_decryptor(EncryptionKind::Aes128, &key)
            .unwrap();
        dec.write_all(&expected).unwrap();
        dec.finish().unwrap();
        let mut pt = Vec::new();
        dec.read_to_end(&mut pt).unwrap();
        assert_eq!(pt, plain, "{name} AES-128 CTR decrypt");

        // HMAC-SHA1 over the ciphertext, truncated to 10 bytes.
        let mut hmac = p.aes().winzip_hmac(&hex(WINZIP_AUTH128));
        for chunk in expected.chunks(5) {
            hmac.write_all(chunk).unwrap();
        }
        assert_eq!(
            hmac.finish(),
            hex10("5b16c0de1db40f516a7c"),
            "{name} WinZip HMAC"
        );
    }
}

const SEVENZ_PLAINTEXT: &str = "030a11181f262d343b424950575e656c737a81888f969da4abb2b9c0c7ced5dce3eaf1f8ff060d141b222930373e454c";
const SEVENZ_CT: &str = "9abc1c53a489c7d90648ddba2b87fc1132bcb0c926adbe996e27272618cbc4e97ce657595b1b54ce910473d163c6e9df";
const SEVENZ_IV: [u8; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];

fn sevenz_password() -> Vec<u8> {
    // "password" as UTF-16LE bytes, the form 7z uses for the key derivation.
    "password"
        .encode_utf16()
        .flat_map(|u| u.to_le_bytes())
        .collect()
}

#[test]
fn sevenz_cbc_known_answers() {
    let password = sevenz_password();
    let salt: Vec<u8> = (0u8..8).collect();
    let plain = hex(SEVENZ_PLAINTEXT);
    let expected = hex(SEVENZ_CT);
    assert_eq!(expected.len(), plain.len());
    assert_eq!(plain.len() % 16, 0);
    for (name, p) in providers() {
        let mut enc = p
            .aes()
            .sevenz_cbc_encryptor(&password, &SEVENZ_IV, 4, Some(&salt))
            .unwrap();
        enc.write_all(&plain).unwrap();
        enc.finish().unwrap();
        let mut ct = Vec::new();
        enc.read_to_end(&mut ct).unwrap();
        assert_eq!(ct, expected, "{name} 7z CBC ciphertext");

        // Chunked: 16-byte blocks written one at a time.
        let mut enc = p
            .aes()
            .sevenz_cbc_encryptor(&password, &SEVENZ_IV, 4, Some(&salt))
            .unwrap();
        let mut ct2 = Vec::new();
        for block in plain.chunks(16) {
            enc.write_all(block).unwrap();
            let mut tmp = [0u8; 16];
            loop {
                match enc.read(&mut tmp) {
                    Ok(0) => break,
                    Ok(n) => ct2.extend_from_slice(&tmp[..n]),
                    Err(e) => panic!("{name} chunked 7z encrypt read: {e}"),
                }
            }
        }
        enc.finish().unwrap();
        let mut tmp = [0u8; 16];
        loop {
            match enc.read(&mut tmp) {
                Ok(0) => break,
                Ok(n) => ct2.extend_from_slice(&tmp[..n]),
                Err(e) => panic!("{name} chunked 7z encrypt drain: {e}"),
            }
        }
        assert_eq!(ct2, expected, "{name} chunked 7z CBC ciphertext");

        let mut dec = p
            .aes()
            .sevenz_cbc_decryptor(&password, &SEVENZ_IV, 4, Some(&salt))
            .unwrap();
        dec.write_all(&expected).unwrap();
        dec.finish().unwrap();
        let mut pt = Vec::new();
        dec.read_to_end(&mut pt).unwrap();
        assert_eq!(pt, plain, "{name} 7z CBC decrypt");

        // No-salt KDF: SHA-256 iterated 2^2 times over the LE counter.
        let mut enc = p
            .aes()
            .sevenz_cbc_encryptor(&password, &SEVENZ_IV, 2, None)
            .unwrap();
        enc.write_all(&plain[..16]).unwrap();
        enc.finish().unwrap();
        let mut ct_nosalt = Vec::new();
        enc.read_to_end(&mut ct_nosalt).unwrap();
        assert_eq!(
            ct_nosalt,
            hex("2bfe8fba756708a9fa135bad1e1287de"),
            "{name} no-salt 7z CBC ciphertext"
        );

        // 7z CBC without padding: a partial trailing block is an error at finish.
        let mut enc = p
            .aes()
            .sevenz_cbc_encryptor(&password, &SEVENZ_IV, 4, Some(&salt))
            .unwrap();
        let partial = enc.write(&plain[..5]).unwrap();
        assert_eq!(partial, 5);
        let mut buf = [0u8; 32];
        let _ = enc.read(&mut buf).unwrap();
        assert!(
            enc.finish().is_err(),
            "{name}: partial 7z CBC block must fail at finish"
        );
    }
}

const ZIPC_PLAINTEXT: &str =
    "000102030405060708090a0b7a697063727970746f207061796c6f61642030313233343536373839";
const ZIPC_CT: &str =
    "ee10ed7753936e6b5c6614f7be6fe54faed63c49427685bf2ba92084887dc7b084f74771843330d5";

#[test]
fn zipcrypto_known_answer() {
    let plain = hex(ZIPC_PLAINTEXT);
    let expected = hex(ZIPC_CT);
    assert_eq!(expected.len(), plain.len());
    for (name, p) in providers() {
        let mut enc = p.zipcrypto().encryptor(b"password").unwrap();
        enc.write_all(&plain).unwrap();
        enc.finish().unwrap();
        let mut ct = Vec::new();
        enc.read_to_end(&mut ct).unwrap();
        assert_eq!(ct, expected, "{name} ZipCrypto ciphertext");

        // Streaming encryption, 3 bytes at a time.
        let mut enc = p.zipcrypto().encryptor(b"password").unwrap();
        let mut ct2 = Vec::new();
        for chunk in plain.chunks(3) {
            enc.write_all(chunk).unwrap();
            let mut tmp = [0u8; 8];
            loop {
                match enc.read(&mut tmp) {
                    Ok(0) => break,
                    Ok(n) => ct2.extend_from_slice(&tmp[..n]),
                    Err(e) => panic!("{name} chunked ZipCrypto read: {e}"),
                }
            }
        }
        enc.finish().unwrap();
        let mut tmp = [0u8; 8];
        loop {
            match enc.read(&mut tmp) {
                Ok(0) => break,
                Ok(n) => ct2.extend_from_slice(&tmp[..n]),
                Err(e) => panic!("{name} chunked ZipCrypto drain: {e}"),
            }
        }
        assert_eq!(ct2, expected, "{name} chunked ZipCrypto ciphertext");

        let mut dec = p.zipcrypto().decryptor(b"password").unwrap();
        dec.write_all(&expected).unwrap();
        dec.finish().unwrap();
        let mut pt = Vec::new();
        dec.read_to_end(&mut pt).unwrap();
        assert_eq!(pt, plain, "{name} ZipCrypto decrypt");
    }
}

#[test]
fn checksum_known_answers() {
    for (name, p) in providers() {
        let c = p.checksum();
        assert_eq!(c.crc32(b"123456789"), 0xcbf4_3926, "{name} crc32");
        assert_eq!(c.crc32(b""), 0, "{name} crc32 empty");
        assert_eq!(c.adler32(b"Wikipedia"), 0x11e6_0398, "{name} adler32");
        assert_eq!(c.adler32(b""), 1, "{name} adler32 empty");

        // Incremental CRC matches the one-shot value and continues state.
        let mut h = c.crc32_new();
        h.update(b"1234");
        h.update(b"56789");
        assert_eq!(h.finalize(), 0xcbf4_3926, "{name} incremental crc32");
        let mid = c.crc32(b"1234");
        assert_eq!(
            c.crc32_update(mid, b"56789"),
            0xcbf4_3926,
            "{name} crc32_update"
        );

        // Long input with a straddling incremental state.
        let data: Vec<u8> = (0u32..1000).map(|i| (i * 7 + 3) as u8).collect();
        let mut h = c.crc32_new();
        for chunk in data.chunks(13) {
            h.update(chunk);
        }
        assert_eq!(
            h.finalize(),
            c.crc32(&data),
            "{name} long incremental crc32"
        );
        let split = c.crc32(&data[..40]);
        assert_eq!(c.crc32_update(split, &data[40..]), c.crc32(&data));
    }
}
