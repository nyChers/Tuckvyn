//! Minimal raw ZIP writer used to build hostile and damaged fixtures that no
//! normal archiver should be asked to produce (zip-slip names, absolute paths,
//! ADS, device names, NUL bytes, symlinks, wrong CRCs, ZipCrypto legacy
//! encryption).
//!
//! Only STORED entries (and pre-encrypted payloads) are supported, which is
//! all the acceptance suite needs. The writer is deliberately dumb: it puts
//! the exact bytes it is given into the archive so the *reader under test* is
//! responsible for rejecting them.
#![allow(dead_code)]

// ---------------------------------------------------------------------------
// CRC-32 (IEEE 802.3, same polynomial as ZIP/gzip)
// ---------------------------------------------------------------------------

const CRC_TABLE: [u32; 256] = {
    let mut table = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
            k += 1;
        }
        table[i] = c;
        i += 1;
    }
    table
};

pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc = CRC_TABLE[((crc ^ b as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    !crc
}

fn crc32_update(crc: u32, b: u8) -> u32 {
    CRC_TABLE[((crc ^ b as u32) & 0xFF) as usize] ^ (crc >> 8)
}

// ---------------------------------------------------------------------------
// ZIP entry description / builder
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct Entry {
    /// Exact bytes stored in the ZIP name field (no sanitising).
    pub name: Vec<u8>,
    /// The logical plaintext of the entry (used for CRC and sizes).
    pub data: Vec<u8>,
    /// Bytes actually stored in the archive payload. When `None`, `data` is
    /// stored as-is (method 0).
    pub payload: Option<Vec<u8>>,
    pub method: u16,
    pub flags: u16,
    pub crc_override: Option<u32>,
    /// External attributes (Unix mode lives in the high 16 bits when
    /// `unix_made_by`).
    pub external_attr: u32,
    pub unix_made_by: bool,
}

impl Entry {
    fn new(name: Vec<u8>, data: Vec<u8>) -> Self {
        let utf8 = std::str::from_utf8(&name).is_ok();
        Entry {
            name,
            data,
            payload: None,
            method: 0,
            flags: if utf8 { 0x0800 } else { 0x0000 },
            crc_override: None,
            external_attr: 0,
            unix_made_by: false,
        }
    }

    /// A regular stored file with a valid UTF-8 name.
    pub fn stored(name: &str, data: impl Into<Vec<u8>>) -> Self {
        Self::new(name.as_bytes().to_vec(), data.into())
    }

    /// A regular stored file whose name bytes are given verbatim (may contain
    /// NUL, backslashes, invalid UTF-8, trailing dots/spaces, ...).
    pub fn stored_raw(name: &[u8], data: impl Into<Vec<u8>>) -> Self {
        Self::new(name.to_vec(), data.into())
    }

    /// A Unix symlink entry: mode S_IFLNK | 0777, payload = link target.
    pub fn symlink(name: &str, target: &[u8]) -> Self {
        let mut e = Self::new(name.as_bytes().to_vec(), target.to_vec());
        e.unix_made_by = true;
        e.external_attr = (0o120777u32) << 16;
        e
    }

    /// A Unix regular file with an explicit permission mode (e.g. 0o100644).
    pub fn unix_file(name: &str, data: impl Into<Vec<u8>>, mode: u32) -> Self {
        let mut e = Self::new(name.as_bytes().to_vec(), data.into());
        e.unix_made_by = true;
        e.external_attr = mode << 16;
        e
    }

    pub fn with_flags(mut self, flags: u16) -> Self {
        self.flags = flags;
        self
    }

    pub fn with_crc(mut self, crc: u32) -> Self {
        self.crc_override = Some(crc);
        self
    }

    pub fn with_payload(mut self, payload: Vec<u8>) -> Self {
        self.payload = Some(payload);
        self
    }
}

#[derive(Clone, Copy, Debug)]
pub struct EntryOffsets {
    /// Offset of the local file header within the archive.
    pub local_header: usize,
    /// Offset of the first payload byte within the archive.
    pub data: usize,
}

/// Build a standard (non-ZIP64) archive from `entries`. Also returns where each
/// entry's payload starts, so callers can corrupt individual bytes.
pub fn build_zip_with_offsets(entries: &[Entry]) -> (Vec<u8>, Vec<EntryOffsets>) {
    let mut out: Vec<u8> = Vec::new();
    let mut central: Vec<u8> = Vec::new();
    let mut offsets: Vec<EntryOffsets> = Vec::new();
    let dos_time: u16 = 0; // 00:00:00
    let dos_date: u16 = 0x0021; // 1980-01-01

    for e in entries {
        let local_header = out.len();
        let payload: &[u8] = match &e.payload {
            Some(p) => p,
            None => &e.data,
        };
        let crc = e.crc_override.unwrap_or_else(|| crc32(&e.data));
        let comp_size = payload.len() as u32;
        let uncomp_size = e.data.len() as u32;

        // Local file header
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed
        out.extend_from_slice(&e.flags.to_le_bytes());
        out.extend_from_slice(&e.method.to_le_bytes());
        out.extend_from_slice(&dos_time.to_le_bytes());
        out.extend_from_slice(&dos_date.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&comp_size.to_le_bytes());
        out.extend_from_slice(&uncomp_size.to_le_bytes());
        out.extend_from_slice(&(e.name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra len
        out.extend_from_slice(&e.name);
        let data_offset = out.len();
        out.extend_from_slice(payload);
        offsets.push(EntryOffsets {
            local_header,
            data: data_offset,
        });

        // Central directory header
        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        let made_by: u16 = if e.unix_made_by { (3u16 << 8) | 20 } else { 20 };
        central.extend_from_slice(&made_by.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes()); // version needed
        central.extend_from_slice(&e.flags.to_le_bytes());
        central.extend_from_slice(&e.method.to_le_bytes());
        central.extend_from_slice(&dos_time.to_le_bytes());
        central.extend_from_slice(&dos_date.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&comp_size.to_le_bytes());
        central.extend_from_slice(&uncomp_size.to_le_bytes());
        central.extend_from_slice(&(e.name.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // extra len
        central.extend_from_slice(&0u16.to_le_bytes()); // comment len
        central.extend_from_slice(&0u16.to_le_bytes()); // disk number start
        central.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
        central.extend_from_slice(&e.external_attr.to_le_bytes());
        central.extend_from_slice(&(local_header as u32).to_le_bytes());
        central.extend_from_slice(&e.name);
    }

    let cd_offset = out.len() as u32;
    let cd_size = central.len() as u32;
    out.extend_from_slice(&central);

    // End of central directory record
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // this disk
    out.extend_from_slice(&0u16.to_le_bytes()); // cd start disk
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // comment len

    (out, offsets)
}

pub fn build_zip(entries: &[Entry]) -> Vec<u8> {
    build_zip_with_offsets(entries).0
}

/// Convenience: valid stored ZIP from (name, data) pairs.
pub fn simple_zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let entries: Vec<Entry> = files
        .iter()
        .map(|(name, data)| Entry::stored(name, data.to_vec()))
        .collect();
    build_zip(&entries)
}

// ---------------------------------------------------------------------------
// ZipCrypto (traditional PKWARE encryption) fixture writer
// ---------------------------------------------------------------------------

struct ZipCrypto {
    k0: u32,
    k1: u32,
    k2: u32,
}

impl ZipCrypto {
    fn new(password: &[u8]) -> Self {
        let mut keys = ZipCrypto {
            k0: 0x1234_5678,
            k1: 0x2345_6789,
            k2: 0x3456_789A,
        };
        for &b in password {
            keys.update(b);
        }
        keys
    }

    fn update(&mut self, plain: u8) {
        self.k0 = crc32_update(self.k0, plain);
        self.k1 = self
            .k1
            .wrapping_add(self.k0 & 0xFF)
            .wrapping_mul(134_775_813)
            .wrapping_add(1);
        self.k2 = crc32_update(self.k2, (self.k1 >> 24) as u8);
    }

    fn stream_byte(&self) -> u8 {
        let temp = (self.k2 | 2) & 0xFFFF;
        ((temp.wrapping_mul(temp ^ 1)) >> 8) as u8
    }

    fn encrypt(&mut self, plain: &[u8]) -> Vec<u8> {
        plain
            .iter()
            .map(|&c| {
                let t = self.stream_byte();
                self.update(c);
                c ^ t
            })
            .collect()
    }
}

/// Build a single-entry STORED ZIP encrypted with traditional PKWARE
/// ("ZipCrypto") encryption, using the classic 12-byte encryption header
/// (11 pseudo-random bytes + CRC high byte as check byte). The general-purpose
/// bit 0 is set; no data descriptor is used.
pub fn build_zipcrypto_zip(name: &str, data: &[u8], password: &str) -> Vec<u8> {
    let crc = crc32(data);
    let mut header = [0u8; 12];
    let mut s: u64 = 0x5A17_0000_0000_0001;
    for b in header.iter_mut().take(11) {
        s = s
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        *b = (s >> 33) as u8;
    }
    header[11] = (crc >> 24) as u8;

    let mut keys = ZipCrypto::new(password.as_bytes());
    let mut payload = keys.encrypt(&header);
    payload.extend_from_slice(&keys.encrypt(data));

    let entry = Entry::stored(name, data.to_vec())
        .with_flags(0x0001 | 0x0800)
        .with_payload(payload);
    build_zip(&[entry])
}

/// Flatten a fixture directory to a simple ZIP (used by CLI tests).
pub fn zip_from_dir(root: &std::path::Path) -> Vec<u8> {
    let mut entries = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for ent in std::fs::read_dir(&dir).expect("read_dir") {
            let ent = ent.expect("entry");
            let path = ent.path();
            let meta = std::fs::symlink_metadata(&path).expect("meta");
            if meta.is_dir() {
                stack.push(path);
            } else if meta.is_file() {
                let rel = path
                    .strip_prefix(root)
                    .expect("rel")
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy().into_owned())
                    .collect::<Vec<_>>()
                    .join("/");
                entries.push(Entry::stored(&rel, std::fs::read(&path).expect("read")));
            }
        }
    }
    build_zip(&entries)
}
