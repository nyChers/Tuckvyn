//! Streaming ZIP writer (Store / Deflate, ZIP64, ZipCrypto, WinZip AES).

use std::fs::{self, File, OpenOptions};
use std::io::{self, BufWriter, Read, Write};
use std::path::PathBuf;
use std::sync::Arc;

use tuckvyn_codec::{CodecProvider, CreateCtx, DeflateLevel};
use tuckvyn_core::{
    AddSource, AddSpec, ArchiveError, ArchiveWriter, CompressionLevel, CreateSpec, EncryptionKind,
    EncryptionSpec, FormatId, Method, MethodChoice, TimeStamp, WriteSummary,
};

use crate::dos::ts_to_dos;
use crate::{
    METHOD_AES, METHOD_DEFLATE, METHOD_STORE, SIG_CENTRAL, SIG_EOCD, SIG_LOCAL, SIG_ZIP64_EOCD,
    SIG_ZIP64_LOCATOR, crc32, random_bytes, sanitize_name, source_mode,
};

const FLAG_ENCRYPTED: u16 = 0x0001;
const FLAG_UTF8: u16 = 0x0800;

const VERSION_DEFAULT: u16 = 20;
const VERSION_ZIP64: u16 = 45;
const VERSION_AES: u16 = 51;
const VERSION_MADE_BY_UNIX: u16 = 0x031E;

const SENTINEL32: u32 = 0xFFFF_FFFF;
const SENTINEL16: u16 = 0xFFFF;

#[derive(Clone, Copy)]
struct AesInfo {
    /// 1 = AES-128, 3 = AES-256.
    strength: u8,
    actual_method: u16,
    /// AE-2 (no CRC in the encrypted data).
    version: u16,
}

struct CentralEntry {
    name: Vec<u8>,
    flags: u16,
    method: u16,
    dos_time: u16,
    dos_date: u16,
    crc: u32,
    comp_size: u64,
    uncomp_size: u64,
    local_offset: u64,
    version_needed: u16,
    aes: Option<AesInfo>,
    /// Full Unix mode (file type | permissions) stored in the upper 16 bits of
    /// the external attributes, or 0 when unknown.
    unix_mode: u32,
    ut_mtime: Option<u32>,
    is_dir: bool,
}

/// ZIP archive writer.
pub struct ZipWriter {
    temp_path: PathBuf,
    out: Option<BufWriter<File>>,
    codec: Arc<dyn CodecProvider>,
    method: MethodChoice,
    level: CompressionLevel,
    encryption: Option<EncryptionSpec>,
    offset: u64,
    entries: Vec<CentralEntry>,
    bytes_in: u64,
}

impl ZipWriter {
    pub(crate) fn create(spec: &CreateSpec, ctx: &CreateCtx) -> Result<Self, ArchiveError> {
        match &spec.method {
            MethodChoice::Auto => {}
            MethodChoice::Specific(Method::Store) | MethodChoice::Specific(Method::Deflate) => {}
            MethodChoice::Specific(other) => {
                return Err(ArchiveError::UnsupportedFeature(match other {
                    Method::Bzip2 => "creating ZIP archives with bzip2 compression",
                    Method::Zstd => "creating ZIP archives with zstd compression",
                    Method::Lzma | Method::Lzma2 | Method::Xz => {
                        "creating ZIP archives with LZMA/XZ compression"
                    }
                    _ => "this compression method for ZIP archives",
                }));
            }
        }
        if let Some(enc) = &spec.encrypt {
            validate_encryption(&enc.kind)?;
        }
        if spec.solid {
            // ZIP has no solid mode; entries are independent. Accept silently.
        }
        let file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&ctx.temp_path)?;
        Ok(Self {
            temp_path: ctx.temp_path.clone(),
            out: Some(BufWriter::new(file)),
            codec: ctx.codec.clone(),
            method: spec.method,
            level: spec.level,
            encryption: spec.encrypt.clone(),
            offset: 0,
            entries: Vec::new(),
            bytes_in: 0,
        })
    }

    fn out(&mut self) -> Result<&mut BufWriter<File>, ArchiveError> {
        self.out
            .as_mut()
            .ok_or_else(|| ArchiveError::internal("ZIP writer already finished"))
    }

    fn write_bytes(&mut self, bytes: &[u8]) -> Result<(), ArchiveError> {
        self.out()?.write_all(bytes)?;
        self.offset += bytes.len() as u64;
        Ok(())
    }

    fn add_entry(&mut self, src: AddSource, add_spec: AddSpec) -> Result<(), ArchiveError> {
        let meta = fs::symlink_metadata(&src.path)?;
        let is_dir = meta.is_dir();
        let is_symlink = meta.file_type().is_symlink();
        if !is_dir && !is_symlink && !meta.is_file() {
            return Err(ArchiveError::UnsupportedFeature(
                "special files (FIFOs, sockets, devices) in ZIP archives",
            ));
        }

        // Name: explicit archive name, else the file name.
        let base = match &src.arcname {
            Some(a) => a.display.clone(),
            None => {
                let name = src
                    .path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("entry");
                name.to_string()
            }
        };
        let name_str = sanitize_name(&base, is_dir);
        if name_str.is_empty() || name_str == "/" {
            return Err(ArchiveError::Io(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("invalid archive entry name for {}", src.path.display()),
            )));
        }
        let name = name_str.into_bytes();
        if name.len() > u16::MAX as usize {
            return Err(ArchiveError::UnsupportedFeature(
                "ZIP entry names longer than 65535 bytes",
            ));
        }

        // Payload bytes as stored (before compression/encryption).
        let data: Vec<u8> = if is_symlink {
            let target = fs::read_link(&src.path)?;
            target.to_string_lossy().into_owned().into_bytes()
        } else if is_dir {
            Vec::new()
        } else {
            fs::read(&src.path)?
        };

        // Mode bits.
        let perms = add_spec
            .unix_mode
            .map(|m| m & 0o7777)
            .or_else(|| source_mode(&meta));
        let full_mode = if is_dir {
            0o040000 | perms.unwrap_or(0o755)
        } else if is_symlink {
            0o120000 | 0o777
        } else {
            0o100000 | perms.unwrap_or(0o644)
        };

        // Timestamps.
        let mtime: TimeStamp = add_spec
            .mtime
            .or_else(|| meta.modified().ok().map(TimeStamp::from_system_time))
            .unwrap_or_else(|| TimeStamp::new(0, 0));
        let (dos_time, dos_date) = ts_to_dos(mtime);
        let ut_mtime = if mtime.secs >= 0 && mtime.secs <= u32::MAX as i64 {
            Some(mtime.secs as u32)
        } else {
            None
        };

        // Compression method.
        let mut method = match add_spec.method.unwrap_or(match self.method {
            MethodChoice::Auto => Method::Deflate,
            MethodChoice::Specific(m) => m,
        }) {
            Method::Store => Method::Store,
            Method::Deflate => Method::Deflate,
            other => {
                return Err(ArchiveError::UnsupportedFeature(match other {
                    Method::Bzip2 => "creating ZIP archives with bzip2 compression",
                    Method::Zstd => "creating ZIP archives with zstd compression",
                    Method::Lzma | Method::Lzma2 | Method::Xz => {
                        "creating ZIP archives with LZMA/XZ compression"
                    }
                    _ => "this compression method for ZIP archives",
                }));
            }
        };
        let level = add_spec.level.unwrap_or(self.level);
        if is_dir || is_symlink || matches!(level, CompressionLevel::Store) {
            method = Method::Store;
        }

        // Encrypt only regular files.
        let encryption: Option<EncryptionSpec> = if is_dir || is_symlink {
            None
        } else {
            match (&add_spec.encryption, &self.encryption) {
                (Some(e), _) => Some(e.clone()),
                (None, Some(e)) => Some(e.clone()),
                (None, None) => None,
            }
        };
        if let Some(enc) = &encryption {
            validate_encryption(&enc.kind)?;
        }

        // Compress.
        let compressed: Vec<u8> = match method {
            Method::Deflate => {
                let mut encoder = self
                    .codec
                    .deflate_encoder(DeflateLevel::from_compression_level(level))?;
                encoder.write_all(&data)?;
                encoder.finish()?;
                let mut out = Vec::new();
                encoder.read_to_end(&mut out)?;
                out
            }
            _ => data.clone(),
        };

        let crc = crc32(&data);
        let mut flags = FLAG_UTF8;
        let mut method_field = if method == Method::Deflate {
            METHOD_DEFLATE
        } else {
            METHOD_STORE
        };
        let mut crc_field = crc;
        let mut aes: Option<AesInfo> = None;
        let mut version_needed = VERSION_DEFAULT;
        let payload: Vec<u8>;
        match encryption.as_ref().map(|e| &e.kind) {
            None => payload = compressed,
            Some(EncryptionKind::ZipCrypto) => {
                flags |= FLAG_ENCRYPTED;
                let password = encryption.as_ref().unwrap().password.expose();
                let mut header = [0u8; 12];
                random_bytes(&mut header[..11])?;
                header[11] = (crc >> 24) as u8;
                let mut codec = self.codec.zipcrypto().encryptor(password)?;
                codec.write_all(&header)?;
                codec.write_all(&compressed)?;
                codec.finish()?;
                let mut out = Vec::new();
                codec.read_to_end(&mut out)?;
                payload = out;
            }
            Some(kind @ (EncryptionKind::Aes128 | EncryptionKind::Aes256)) => {
                flags |= FLAG_ENCRYPTED;
                let password = encryption.as_ref().unwrap().password.expose();
                let (key_len, strength) = if *kind == EncryptionKind::Aes128 {
                    (16usize, 1u8)
                } else {
                    (32usize, 3u8)
                };
                let mut salt = vec![0u8; key_len / 2];
                random_bytes(&mut salt)?;
                let aes_ops = self.codec.aes();
                let keys = aes_ops.winzip_kdf(*kind, password, &salt)?;
                let mut ctr =
                    aes_ops.winzip_ctr_encryptor(*kind, &keys.encryption_key[..key_len])?;
                ctr.write_all(&compressed)?;
                ctr.finish()?;
                let mut cipher = Vec::new();
                ctr.read_to_end(&mut cipher)?;
                drop(ctr);
                let mut hmac = aes_ops.winzip_hmac(&keys.authentication_key[..key_len]);
                hmac.write_all(&cipher)?;
                let mac = hmac.finish();
                let mut out = Vec::with_capacity(salt.len() + 2 + cipher.len() + mac.len());
                out.extend_from_slice(&salt);
                out.extend_from_slice(&keys.verifier);
                out.extend_from_slice(&cipher);
                out.extend_from_slice(&mac);
                payload = out;
                method_field = METHOD_AES;
                crc_field = 0;
                aes = Some(AesInfo {
                    strength,
                    actual_method: method_field_actual(method),
                    version: 2,
                });
                version_needed = VERSION_AES;
            }
            Some(_) => {
                return Err(ArchiveError::UnsupportedFeature(
                    "this ZIP encryption scheme",
                ));
            }
        }

        // ZIP64 local extra when a size field cannot hold the value.
        let need_zip64_local =
            data.len() as u64 >= SENTINEL32 as u64 || payload.len() as u64 >= SENTINEL32 as u64;
        if need_zip64_local {
            version_needed = version_needed.max(VERSION_ZIP64);
        }

        let mut extra = Vec::new();
        if need_zip64_local {
            extra.extend_from_slice(&0x0001u16.to_le_bytes());
            extra.extend_from_slice(&16u16.to_le_bytes());
            extra.extend_from_slice(&(data.len() as u64).to_le_bytes());
            extra.extend_from_slice(&(payload.len() as u64).to_le_bytes());
        }
        if let Some(a) = aes {
            extra.extend_from_slice(&0x9901u16.to_le_bytes());
            extra.extend_from_slice(&7u16.to_le_bytes());
            extra.extend_from_slice(&a.version.to_le_bytes());
            extra.extend_from_slice(b"AE");
            extra.push(a.strength);
            extra.extend_from_slice(&a.actual_method.to_le_bytes());
        }
        if let Some(m) = ut_mtime {
            extra.extend_from_slice(&0x5455u16.to_le_bytes());
            extra.extend_from_slice(&5u16.to_le_bytes());
            extra.push(0x01);
            extra.extend_from_slice(&m.to_le_bytes());
        }
        if extra.len() > u16::MAX as usize {
            return Err(ArchiveError::UnsupportedFeature(
                "ZIP local header extra field too large",
            ));
        }

        // Local file header.
        let local_offset = self.offset;
        let mut header = Vec::with_capacity(30 + name.len() + extra.len());
        header.extend_from_slice(&SIG_LOCAL.to_le_bytes());
        header.extend_from_slice(&version_needed.to_le_bytes());
        header.extend_from_slice(&flags.to_le_bytes());
        header.extend_from_slice(&method_field.to_le_bytes());
        header.extend_from_slice(&dos_time.to_le_bytes());
        header.extend_from_slice(&dos_date.to_le_bytes());
        header.extend_from_slice(&crc_field.to_le_bytes());
        let comp32 = if need_zip64_local {
            SENTINEL32
        } else {
            payload.len() as u32
        };
        let uncomp32 = if need_zip64_local {
            SENTINEL32
        } else {
            data.len() as u32
        };
        header.extend_from_slice(&comp32.to_le_bytes());
        header.extend_from_slice(&uncomp32.to_le_bytes());
        header.extend_from_slice(&(name.len() as u16).to_le_bytes());
        header.extend_from_slice(&(extra.len() as u16).to_le_bytes());
        header.extend_from_slice(&name);
        header.extend_from_slice(&extra);
        self.write_bytes(&header)?;
        self.write_bytes(&payload)?;

        if !is_dir && !is_symlink {
            self.bytes_in += data.len() as u64;
        }

        self.entries.push(CentralEntry {
            name,
            flags,
            method: method_field,
            dos_time,
            dos_date,
            crc: crc_field,
            comp_size: payload.len() as u64,
            uncomp_size: data.len() as u64,
            local_offset,
            version_needed,
            aes,
            unix_mode: full_mode,
            ut_mtime,
            is_dir,
        });
        Ok(())
    }

    fn write_finish(&mut self) -> Result<WriteSummary, ArchiveError> {
        // Central directory.
        let cd_offset = self.offset;
        let mut cd = Vec::new();
        for ce in &self.entries {
            let mut z = Vec::new();
            if ce.uncomp_size >= SENTINEL32 as u64 {
                z.push(ce.uncomp_size);
            }
            if ce.comp_size >= SENTINEL32 as u64 {
                z.push(ce.comp_size);
            }
            if ce.local_offset >= SENTINEL32 as u64 {
                z.push(ce.local_offset);
            }
            let mut extra = Vec::new();
            if !z.is_empty() {
                extra.extend_from_slice(&0x0001u16.to_le_bytes());
                extra.extend_from_slice(&((z.len() * 8) as u16).to_le_bytes());
                for v in &z {
                    extra.extend_from_slice(&v.to_le_bytes());
                }
            }
            if let Some(a) = ce.aes {
                extra.extend_from_slice(&0x9901u16.to_le_bytes());
                extra.extend_from_slice(&7u16.to_le_bytes());
                extra.extend_from_slice(&a.version.to_le_bytes());
                extra.extend_from_slice(b"AE");
                extra.push(a.strength);
                extra.extend_from_slice(&a.actual_method.to_le_bytes());
            }
            if let Some(m) = ce.ut_mtime {
                extra.extend_from_slice(&0x5455u16.to_le_bytes());
                extra.extend_from_slice(&5u16.to_le_bytes());
                extra.push(0x01);
                extra.extend_from_slice(&m.to_le_bytes());
            }
            if extra.len() > u16::MAX as usize || ce.name.len() > u16::MAX as usize {
                return Err(ArchiveError::UnsupportedFeature(
                    "ZIP central directory field too large",
                ));
            }
            let comp32 = if ce.comp_size >= SENTINEL32 as u64 {
                SENTINEL32
            } else {
                ce.comp_size as u32
            };
            let uncomp32 = if ce.uncomp_size >= SENTINEL32 as u64 {
                SENTINEL32
            } else {
                ce.uncomp_size as u32
            };
            let offset32 = if ce.local_offset >= SENTINEL32 as u64 {
                SENTINEL32
            } else {
                ce.local_offset as u32
            };
            let external = ((ce.unix_mode & 0xFFFF) << 16) | if ce.is_dir { 0x10 } else { 0 };
            cd.extend_from_slice(&SIG_CENTRAL.to_le_bytes());
            cd.extend_from_slice(&VERSION_MADE_BY_UNIX.to_le_bytes());
            cd.extend_from_slice(&ce.version_needed.to_le_bytes());
            cd.extend_from_slice(&ce.flags.to_le_bytes());
            cd.extend_from_slice(&ce.method.to_le_bytes());
            cd.extend_from_slice(&ce.dos_time.to_le_bytes());
            cd.extend_from_slice(&ce.dos_date.to_le_bytes());
            cd.extend_from_slice(&ce.crc.to_le_bytes());
            cd.extend_from_slice(&comp32.to_le_bytes());
            cd.extend_from_slice(&uncomp32.to_le_bytes());
            cd.extend_from_slice(&(ce.name.len() as u16).to_le_bytes());
            cd.extend_from_slice(&(extra.len() as u16).to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes()); // comment length
            cd.extend_from_slice(&0u16.to_le_bytes()); // disk number start
            cd.extend_from_slice(&0u16.to_le_bytes()); // internal attributes
            cd.extend_from_slice(&external.to_le_bytes());
            cd.extend_from_slice(&offset32.to_le_bytes());
            cd.extend_from_slice(&ce.name);
            cd.extend_from_slice(&extra);
        }
        self.write_bytes(&cd)?;
        let cd_size = cd.len() as u64;

        let count = self.entries.len() as u64;
        let need_zip64 = count >= SENTINEL16 as u64
            || cd_size >= SENTINEL32 as u64
            || cd_offset >= SENTINEL32 as u64;

        if need_zip64 {
            let z64_offset = self.offset;
            let mut z = Vec::with_capacity(56 + 20);
            z.extend_from_slice(&SIG_ZIP64_EOCD.to_le_bytes());
            z.extend_from_slice(&44u64.to_le_bytes()); // size of remaining record
            z.extend_from_slice(&VERSION_ZIP64.to_le_bytes()); // version made by
            z.extend_from_slice(&VERSION_ZIP64.to_le_bytes()); // version needed
            z.extend_from_slice(&0u32.to_le_bytes()); // number of this disk
            z.extend_from_slice(&0u32.to_le_bytes()); // disk with central directory
            z.extend_from_slice(&count.to_le_bytes()); // entries on this disk
            z.extend_from_slice(&count.to_le_bytes()); // entries total
            z.extend_from_slice(&cd_size.to_le_bytes());
            z.extend_from_slice(&cd_offset.to_le_bytes());
            z.extend_from_slice(&SIG_ZIP64_LOCATOR.to_le_bytes());
            z.extend_from_slice(&0u32.to_le_bytes()); // disk with zip64 EOCD
            z.extend_from_slice(&z64_offset.to_le_bytes());
            z.extend_from_slice(&1u32.to_le_bytes()); // total disks
            self.write_bytes(&z)?;
        }

        let entries16 = if count >= SENTINEL16 as u64 {
            SENTINEL16
        } else {
            count as u16
        };
        let cd_size32 = if cd_size >= SENTINEL32 as u64 {
            SENTINEL32
        } else {
            cd_size as u32
        };
        let cd_offset32 = if cd_offset >= SENTINEL32 as u64 {
            SENTINEL32
        } else {
            cd_offset as u32
        };
        let mut eocd = Vec::with_capacity(22);
        eocd.extend_from_slice(&SIG_EOCD.to_le_bytes());
        eocd.extend_from_slice(&0u16.to_le_bytes());
        eocd.extend_from_slice(&0u16.to_le_bytes());
        eocd.extend_from_slice(&entries16.to_le_bytes());
        eocd.extend_from_slice(&entries16.to_le_bytes());
        eocd.extend_from_slice(&cd_size32.to_le_bytes());
        eocd.extend_from_slice(&cd_offset32.to_le_bytes());
        eocd.extend_from_slice(&0u16.to_le_bytes());
        self.write_bytes(&eocd)?;

        // Flush and close through the Option so `finish` can drop the handle.
        let mut out = self
            .out
            .take()
            .ok_or_else(|| ArchiveError::internal("ZIP writer already finished"))?;
        out.flush()?;
        let file = out
            .into_inner()
            .map_err(|e| ArchiveError::Io(e.into_error()))?;
        let bytes_out = file.metadata()?.len();
        drop(file);

        Ok(WriteSummary {
            entries: count,
            bytes_in: self.bytes_in,
            bytes_out,
            warnings: Vec::new(),
        })
    }
}

fn method_field_actual(method: Method) -> u16 {
    match method {
        Method::Deflate => METHOD_DEFLATE,
        _ => METHOD_STORE,
    }
}

fn validate_encryption(kind: &EncryptionKind) -> Result<(), ArchiveError> {
    match kind {
        EncryptionKind::ZipCrypto | EncryptionKind::Aes128 | EncryptionKind::Aes256 => Ok(()),
        EncryptionKind::Unknown => Err(ArchiveError::UnsupportedFeature(
            "creating ZIP archives with an unspecified encryption scheme",
        )),
    }
}

impl ArchiveWriter for ZipWriter {
    fn format(&self) -> FormatId {
        FormatId::Zip
    }

    fn add(&mut self, src: AddSource, spec: AddSpec) -> Result<(), ArchiveError> {
        self.add_entry(src, spec)
    }

    fn finish(mut self: Box<Self>) -> Result<WriteSummary, ArchiveError> {
        self.write_finish()
    }

    fn abort(mut self: Box<Self>) {
        self.out = None;
        let _ = fs::remove_file(&self.temp_path);
    }
}
