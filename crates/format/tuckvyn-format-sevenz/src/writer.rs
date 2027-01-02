use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use sevenz_rust2::encoder_options::{AesEncoderOptions, Lzma2Options};
use sevenz_rust2::{
    ArchiveEntry, ArchiveWriter as SzArchiveWriter, EncoderConfiguration, EncoderMethod, NtTime,
    SourceReader,
};
use tuckvyn_codec::CreateCtx;
use tuckvyn_core::{
    AddSource, AddSpec, ArchiveError, ArchiveWriter, CreateSpec, EncryptionKind, FormatId, Method,
    MethodChoice, TimeStamp, WriteSummary,
};

use crate::error::map_error;
use crate::password::from_secret_bytes;

pub(crate) struct SevenZWriter {
    inner: Option<SzArchiveWriter<File>>,
    temp_path: PathBuf,
    entries: u64,
    bytes_in: u64,
    encrypted: bool,
    solid: bool,
    /// Files accumulated for a single solid block when `spec.solid` is set.
    pending: Vec<(ArchiveEntry, PathBuf)>,
}

fn entry_name(src: &AddSource) -> Result<String, ArchiveError> {
    let raw = match &src.arcname {
        Some(a) => a.as_str().to_string(),
        None => src
            .path
            .file_name()
            .and_then(|n| n.to_str())
            .map(|s| s.to_string())
            .ok_or_else(|| {
                ArchiveError::Io(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "source path has no UTF-8 file name",
                ))
            })?,
    };
    let mut name = raw.replace('\\', "/");
    while let Some(rest) = name.strip_prefix('/') {
        name = rest.to_string();
    }
    while let Some(rest) = name.strip_prefix("./") {
        name = rest.to_string();
    }
    let name = name.trim_end_matches('/').to_string();
    if name.is_empty() {
        return Err(ArchiveError::Io(io::Error::new(
            io::ErrorKind::InvalidInput,
            "empty 7z entry name",
        )));
    }
    Ok(name)
}

impl SevenZWriter {
    pub(crate) fn create(
        path: &Path,
        spec: &CreateSpec,
        ctx: &CreateCtx,
    ) -> Result<Box<dyn ArchiveWriter>, ArchiveError> {
        let _ = path; // the writer only ever touches ctx.temp_path
        let temp_path = ctx.temp_path.clone();
        if let Some(parent) = temp_path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent).map_err(ArchiveError::Io)?;
        }
        let file = File::create(&temp_path).map_err(ArchiveError::Io)?;
        let mut w = SzArchiveWriter::new(file).map_err(map_error)?;

        let method = match spec.method {
            MethodChoice::Auto => Method::Lzma2,
            MethodChoice::Specific(m) => m,
        };
        let mut methods: Vec<EncoderConfiguration> = Vec::new();
        let mut aes: Option<EncoderConfiguration> = None;
        if let Some(enc) = &spec.encrypt {
            if enc.kind != EncryptionKind::Aes256 {
                return Err(ArchiveError::UnsupportedFeature(
                    "7z writer supports only AES-256 encryption",
                ));
            }
            if enc.password.is_empty() {
                return Err(ArchiveError::Io(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "7z encryption requires a non-empty password",
                )));
            }
            aes = Some(AesEncoderOptions::new(from_secret_bytes(enc.password.expose())).into());
        }
        match method {
            Method::Store => {
                // Stored + encrypted: the only coder is AES.
                if aes.is_none() {
                    methods.push(EncoderMethod::COPY.into());
                }
            }
            Method::Lzma2 => {
                methods.push(Lzma2Options::from_level(spec.level.lzma_preset()).into());
            }
            _ => {
                return Err(ArchiveError::UnsupportedFeature(
                    "7z writer supports only Store and LZMA2",
                ));
            }
        }
        let has_aes = aes.is_some();
        if let Some(a) = aes {
            // AES is the outer coder (first in the chain), matching
            // sevenz-rust2's own `compress_encrypted` helper.
            methods.insert(0, a);
            // Keep the header plaintext so the entry list is visible without
            // a password. The reader still opens header-encrypted archives.
            w.set_encrypt_header(false);
        }
        if !methods.is_empty() {
            w.set_content_methods(methods);
        }
        Ok(Box::new(SevenZWriter {
            inner: Some(w),
            temp_path,
            entries: 0,
            bytes_in: 0,
            encrypted: has_aes,
            solid: spec.solid,
            pending: Vec::new(),
        }))
    }

    fn writer(&mut self) -> Result<&mut SzArchiveWriter<File>, ArchiveError> {
        self.inner
            .as_mut()
            .ok_or_else(|| ArchiveError::internal("7z writer already finished"))
    }
}

impl ArchiveWriter for SevenZWriter {
    fn format(&self) -> FormatId {
        FormatId::SevenZ
    }

    fn add(&mut self, src: AddSource, spec: AddSpec) -> Result<(), ArchiveError> {
        // Per-entry overrides are not representable with sevenz-rust2's
        // streaming writer; reject them instead of silently ignoring them.
        if spec.method.is_some() {
            return Err(ArchiveError::UnsupportedFeature(
                "7z writer does not support per-entry compression method overrides",
            ));
        }
        if spec.level.is_some() {
            return Err(ArchiveError::UnsupportedFeature(
                "7z writer does not support per-entry compression level overrides",
            ));
        }
        if spec.encryption.is_some() && !self.encrypted {
            return Err(ArchiveError::UnsupportedFeature(
                "7z writer cannot add an encrypted entry to an unencrypted archive",
            ));
        }

        let md = fs::metadata(&src.path).map_err(ArchiveError::Io)?;
        let is_dir = md.is_dir();
        if !is_dir && !md.is_file() {
            return Err(ArchiveError::UnsupportedFeature(
                "7z writer supports only regular files and directories",
            ));
        }
        let name = entry_name(&src)?;
        let mut entry = if is_dir {
            ArchiveEntry::new_directory(&name)
        } else {
            ArchiveEntry::new_file(&name)
        };
        if !is_dir {
            entry.size = md.len();
        }
        let mtime = spec
            .mtime
            .or_else(|| md.modified().ok().map(TimeStamp::from_system_time));
        if let Some(ts) = mtime
            && let Ok(nt) = NtTime::try_from(ts.to_system_time())
        {
            entry.last_modified_date = nt;
            entry.has_last_modified_date = true;
        }
        let mut attrs = if is_dir { 0x10u32 } else { 0x20u32 };
        if md.permissions().readonly() {
            attrs |= 0x1;
        }
        entry.windows_attributes = attrs;
        entry.has_windows_attributes = true;

        if is_dir {
            self.writer()?
                .push_archive_entry::<File>(entry, None)
                .map_err(map_error)?;
        } else if self.solid {
            self.bytes_in += md.len();
            self.pending.push((entry, src.path.clone()));
        } else {
            let file = File::open(&src.path).map_err(ArchiveError::Io)?;
            self.writer()?
                .push_archive_entry(entry, Some(file))
                .map_err(map_error)?;
            self.bytes_in += md.len();
        }
        self.entries += 1;
        Ok(())
    }

    fn finish(mut self: Box<Self>) -> Result<WriteSummary, ArchiveError> {
        let mut w = self
            .inner
            .take()
            .ok_or_else(|| ArchiveError::internal("7z writer already finished"))?;
        if !self.pending.is_empty() {
            let pending = std::mem::take(&mut self.pending);
            let mut entries = Vec::with_capacity(pending.len());
            let mut readers = Vec::with_capacity(pending.len());
            for (entry, path) in pending {
                let f = File::open(&path).map_err(ArchiveError::Io)?;
                readers.push(SourceReader::new(f));
                entries.push(entry);
            }
            w.push_archive_entries(entries, readers)
                .map_err(map_error)?;
        }
        let file = w.finish().map_err(ArchiveError::Io)?;
        drop(file);
        let bytes_out = fs::metadata(&self.temp_path).map(|m| m.len()).unwrap_or(0);
        Ok(WriteSummary {
            entries: self.entries,
            bytes_in: self.bytes_in,
            bytes_out,
            warnings: Vec::new(),
        })
    }

    fn abort(self: Box<Self>) {
        let path = self.temp_path.clone();
        drop(self);
        let _ = fs::remove_file(path);
    }
}
