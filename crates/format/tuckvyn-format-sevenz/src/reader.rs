use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, sync_channel};
use std::time::SystemTime;

use sevenz_rust2::{ArchiveReader as SzArchiveReader, EntryDecision, Password};
use tuckvyn_codec::{FormatFactory, OpenCtx};
use tuckvyn_core::{
    ArchPath, ArchiveError, ArchiveReader, Attributes, CreateSpec, EncryptionKind, EntryId,
    EntryKind, EntryMeta, EntryStream, FormatCapabilities, FormatId, Method, Probe, TestSink,
    TimeStamp,
};

use crate::error::map_error;
use crate::password::from_secret_bytes;
use crate::writer::SevenZWriter;

const MAGIC: [u8; 6] = [0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C];
const STREAM_READ_METHODS: &[Method] = &[Method::Store, Method::Lzma, Method::Lzma2, Method::Bzip2];
const STREAM_WRITE_METHODS: &[Method] = &[Method::Store, Method::Lzma2];

pub struct SevenZFormat;

impl FormatFactory for SevenZFormat {
    fn id(&self) -> FormatId {
        FormatId::SevenZ
    }

    fn probe(&self, path: &Path, head: &[u8]) -> Option<Probe> {
        if head.starts_with(&MAGIC) {
            return Some(Probe::STRONG);
        }
        let is_7z_ext = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("7z"));
        if is_7z_ext {
            return Some(Probe::WEAK);
        }
        None
    }

    fn open(&self, path: &Path, ctx: &OpenCtx) -> Result<Box<dyn ArchiveReader>, ArchiveError> {
        SevenZReader::open(path, ctx)
    }

    fn create(
        &self,
        path: &Path,
        spec: &CreateSpec,
        ctx: &tuckvyn_codec::CreateCtx,
    ) -> Result<Box<dyn tuckvyn_core::ArchiveWriter>, ArchiveError> {
        SevenZWriter::create(path, spec, ctx)
    }

    fn capabilities(&self) -> FormatCapabilities {
        FormatCapabilities {
            can_read: true,
            can_write: true,
            read_methods: STREAM_READ_METHODS,
            write_methods: STREAM_WRITE_METHODS,
            supports_solid: true,
            supports_encrypted_headers: false,
            supports_multi_volume_read: false,
            supports_multi_volume_write: false,
            supports_aes256_write: true,
            supports_fast_random_access: false,
            supports_edit: false,
            supports_raw_copy: false,
            supports_split_write: false,
            supports_parallel_entries: false,
        }
    }
}

/// Message sent from the decoder thread to the entry stream.
enum Msg {
    Data(Vec<u8>),
    Failed(ArchiveError),
    Eof,
}

/// Spawn a decoder thread that streams one entry out of a fresh
/// `ArchiveReader`. Data flows through a bounded channel, so memory stays
/// bounded even for huge or solid archives.
fn spawn_entry(path: &Path, password: Password, target_pos: usize) -> Receiver<Msg> {
    let (tx, rx) = sync_channel::<Msg>(8);
    let path = path.to_path_buf();
    std::thread::spawn(move || {
        let reader = match SzArchiveReader::open(&path, password) {
            Ok(r) => r,
            Err(e) => {
                let _ = tx.send(Msg::Failed(map_error(e)));
                return;
            }
        };
        let mut index = 0usize;
        let mut found = false;
        let result = {
            let mut reader = reader;
            // `for_each_entries` visits streamed files block by block first
            // and entries without data afterwards, which is not the order of
            // `archive.files`. `target_pos` is already expressed in callback
            // order (see `SevenZReader::open`).
            reader.for_each_entries_with_decision(|_entry, stream| {
                let mine = index;
                index += 1;
                if mine != target_pos {
                    return Ok(EntryDecision::Continue);
                }
                found = true;
                let mut buf = vec![0u8; 64 * 1024];
                loop {
                    match stream.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => {
                            if tx.send(Msg::Data(buf[..n].to_vec())).is_err() {
                                // Receiver went away: stop decompressing.
                                return Ok(EntryDecision::Stop);
                            }
                        }
                        // Let sevenz-rust2 classify the error: it turns a read
                        // failure on an encrypted stream into MaybeBadPassword
                        // and keeps checksum failures distinguishable.
                        Err(e) => return Err(sevenz_rust2::Error::from(e)),
                    }
                }
                Ok(EntryDecision::Stop)
            })
        };
        match result {
            Ok(()) if found => {
                let _ = tx.send(Msg::Eof);
            }
            Ok(()) => {
                let _ = tx.send(Msg::Failed(ArchiveError::internal(format!(
                    "7z entry position {target_pos} was not visited"
                ))));
            }
            Err(e) => {
                let _ = tx.send(Msg::Failed(map_error(e)));
            }
        }
    });
    rx
}

struct SevenZStream {
    rx: Receiver<Msg>,
    cur: Vec<u8>,
    pos: usize,
    done: bool,
    meta: EntryMeta,
}

impl Read for SevenZStream {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if self.done || out.is_empty() {
            return Ok(0);
        }
        loop {
            if self.pos < self.cur.len() {
                let n = (self.cur.len() - self.pos).min(out.len());
                out[..n].copy_from_slice(&self.cur[self.pos..self.pos + n]);
                self.pos += n;
                return Ok(n);
            }
            match self.rx.recv() {
                Ok(Msg::Data(chunk)) => {
                    if chunk.is_empty() {
                        continue;
                    }
                    self.cur = chunk;
                    self.pos = 0;
                }
                Ok(Msg::Failed(e)) => {
                    self.done = true;
                    // Keep the structured ArchiveError as the inner payload so
                    // the extraction pipeline can classify password failures
                    // (PasswordRequired / WrongPassword) instead of seeing a
                    // generic corrupt-archive read error.
                    return Err(io::Error::other(e));
                }
                Ok(Msg::Eof) => {
                    self.done = true;
                    return Ok(0);
                }
                Err(_) => {
                    self.done = true;
                    return Err(io::Error::new(
                        io::ErrorKind::UnexpectedEof,
                        "7z decoder stopped unexpectedly",
                    ));
                }
            }
        }
    }
}

impl EntryStream for SevenZStream {
    fn meta(&self) -> &EntryMeta {
        &self.meta
    }
}

pub(crate) struct SevenZReader {
    path: PathBuf,
    password: Password,
    entries: Vec<EntryMeta>,
    /// Callback position of each `archive.files` index, as visited by
    /// `ArchiveReader::for_each_entries*`: block-backed entries first (in file
    /// order), then entries without data (in file order).
    callback_order: Vec<usize>,
}

fn nt_to_timestamp(raw: sevenz_rust2::NtTime) -> Option<TimeStamp> {
    let ft: u64 = raw.into();
    const EPOCH_TICKS: u64 = 116_444_736_000_000_000;
    if ft < EPOCH_TICKS {
        return None;
    }
    let ticks = ft - EPOCH_TICKS;
    Some(TimeStamp::new(
        (ticks / 10_000_000) as i64,
        ((ticks % 10_000_000) * 100) as u32,
    ))
}

impl SevenZReader {
    fn open(path: &Path, ctx: &OpenCtx) -> Result<Box<dyn ArchiveReader>, ArchiveError> {
        let password = match &ctx.password {
            Some(p) => from_secret_bytes(p.expose()),
            None => Password::empty(),
        };
        let reader = SzArchiveReader::open(path, password.clone()).map_err(|e| {
            // A wrong password for an encrypted header shows up as a header
            // checksum failure; with a supplied password that means the
            // password is wrong (the app's message covers both causes).
            match &e {
                sevenz_rust2::Error::ChecksumVerificationFailed
                | sevenz_rust2::Error::NextHeaderCrcMismatch
                    if ctx.password.is_some() =>
                {
                    ArchiveError::WrongPassword
                }
                _ => map_error(e),
            }
        })?;
        let archive = reader.archive();
        let is_solid = archive.is_solid;
        let mut callback_order = vec![0usize; archive.files.len()];
        let mut next_pos = 0usize;
        for (idx, block) in archive.stream_map.file_block_index.iter().enumerate() {
            if block.is_some() {
                callback_order[idx] = next_pos;
                next_pos += 1;
            }
        }
        for (idx, block) in archive.stream_map.file_block_index.iter().enumerate() {
            if block.is_none() {
                callback_order[idx] = next_pos;
                next_pos += 1;
            }
        }
        let mut entries = Vec::with_capacity(archive.files.len());
        for (idx, f) in archive.files.iter().enumerate() {
            let display = f.name.trim_end_matches('/').replace('\\', "/");
            let display = if display.is_empty() {
                f.name.clone()
            } else {
                display
            };
            let kind = if f.is_directory {
                EntryKind::Dir
            } else {
                EntryKind::File
            };
            let mut meta = EntryMeta::new(EntryId(idx as u64), ArchPath::from_utf8(display), kind);
            if f.has_stream {
                meta.size = Some(f.size);
                meta.compressed_size = Some(f.compressed_size);
                if f.has_crc {
                    meta.crc32 = Some(f.crc as u32);
                }
            }
            if f.has_last_modified_date {
                meta.mtime = nt_to_timestamp(f.last_modified_date);
            }
            if f.has_windows_attributes {
                meta.attributes = Attributes {
                    dos: Some(f.windows_attributes),
                    unix_mode: None,
                    readonly: f.windows_attributes & 0x1 != 0,
                };
            }
            if archive.is_file_encrypted(idx) {
                meta.encrypted = Some(EncryptionKind::Aes256);
            }
            meta.is_solid = is_solid;
            entries.push(meta);
        }
        Ok(Box::new(SevenZReader {
            path: path.to_path_buf(),
            password,
            entries,
            callback_order,
        }))
    }

    fn meta_by_id(&self, id: EntryId) -> Result<&EntryMeta, ArchiveError> {
        self.entries
            .iter()
            .find(|e| e.id == id)
            .ok_or_else(|| ArchiveError::internal(format!("unknown entry id {}", id.0)))
    }

    fn index_by_id(&self, id: EntryId) -> Result<usize, ArchiveError> {
        self.entries
            .iter()
            .position(|e| e.id == id)
            .ok_or_else(|| ArchiveError::internal(format!("unknown entry id {}", id.0)))
    }

    fn make_stream(&self, idx: usize, password: Password) -> SevenZStream {
        let meta = self.entries[idx].clone();
        let rx = spawn_entry(&self.path, password, self.callback_order[idx]);
        SevenZStream {
            rx,
            cur: Vec::new(),
            pos: 0,
            done: false,
            meta,
        }
    }
}

impl ArchiveReader for SevenZReader {
    fn format(&self) -> FormatId {
        FormatId::SevenZ
    }

    fn capabilities(&self) -> FormatCapabilities {
        SevenZFormat.capabilities()
    }

    fn len(&self) -> u64 {
        self.entries.len() as u64
    }

    fn entry(&self, id: EntryId) -> Result<EntryMeta, ArchiveError> {
        self.meta_by_id(id).cloned()
    }

    fn iter_entries(&mut self) -> Box<dyn Iterator<Item = Result<EntryMeta, ArchiveError>> + '_> {
        Box::new(self.entries.iter().cloned().map(Ok))
    }

    fn open_entry(&mut self, id: EntryId) -> Result<Box<dyn EntryStream + '_>, ArchiveError> {
        let idx = self.index_by_id(id)?;
        if matches!(self.entries[idx].kind, EntryKind::Dir) {
            return Err(ArchiveError::internal(format!(
                "entry {} is a directory",
                self.entries[idx].path.display
            )));
        }
        Ok(Box::new(self.make_stream(idx, self.password.clone())))
    }

    fn open_entry_stream(
        &self,
        id: EntryId,
        password: Option<tuckvyn_core::SecretBytes>,
    ) -> Result<Box<dyn EntryStream + Send>, ArchiveError> {
        let idx = self.index_by_id(id)?;
        if matches!(self.entries[idx].kind, EntryKind::Dir) {
            return Err(ArchiveError::internal(format!(
                "entry {} is a directory",
                self.entries[idx].path.display
            )));
        }
        let password = match password {
            Some(p) => from_secret_bytes(p.expose()),
            None => self.password.clone(),
        };
        Ok(Box::new(self.make_stream(idx, password)))
    }

    fn test(&mut self, sink: &mut dyn TestSink) -> Result<(), ArchiveError> {
        let entries = self.entries.clone();
        for (idx, meta) in entries.iter().enumerate() {
            if sink.is_cancelled() {
                return Err(ArchiveError::Cancelled);
            }
            sink.on_entry_start(meta);
            if sink.is_cancelled() {
                return Err(ArchiveError::Cancelled);
            }
            if matches!(meta.kind, EntryKind::Dir) {
                sink.on_entry_result(meta, &Ok(()));
                continue;
            }
            let rx = spawn_entry(&self.path, self.password.clone(), self.callback_order[idx]);
            let result = loop {
                if sink.is_cancelled() {
                    // Dropping `rx` stops the decoder thread at its next send.
                    return Err(ArchiveError::Cancelled);
                }
                match rx.recv() {
                    Ok(Msg::Data(chunk)) => sink.write(&chunk),
                    Ok(Msg::Failed(e)) => break Err(e),
                    Ok(Msg::Eof) => break Ok(()),
                    Err(_) => {
                        break Err(ArchiveError::CorruptArchive {
                            detail: "7z decoder stopped unexpectedly".into(),
                        });
                    }
                }
            };
            if matches!(&result, Err(ArchiveError::Cancelled)) {
                return Err(ArchiveError::Cancelled);
            }
            sink.on_entry_result(meta, &result);
        }
        sink.on_archive_result(&Ok(()));
        Ok(())
    }
}

/// Convert a unix timestamp to a `SystemTime` (used by tests / writer).
#[allow(dead_code)]
fn system_time_to_nt(t: SystemTime) -> Option<sevenz_rust2::NtTime> {
    sevenz_rust2::NtTime::try_from(t).ok()
}
