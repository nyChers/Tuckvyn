use tuckvyn_core::ArchiveError;

/// Map a `sevenz_rust2::Error` onto the Tuckvyn error model.
///
/// A wrong password on an encrypted 7z header surfaces as a CRC/checksum
/// failure from the library, so those are reported as `WrongPassword` (the
/// app's message covers "wrong password or damaged file").
pub(crate) fn map_error(err: sevenz_rust2::Error) -> ArchiveError {
    use sevenz_rust2::Error as E;
    match err {
        E::Io(e, _) => map_io_error(e),
        E::FileOpen(e, _) => ArchiveError::Io(e),
        E::FileNotFound => ArchiveError::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "7z file not found",
        )),
        E::BadSignature(_) => ArchiveError::UnsupportedFormat,
        E::UnsupportedVersion { .. } => ArchiveError::UnsupportedFeature("unsupported 7z version"),
        E::PasswordRequired => ArchiveError::PasswordRequired,
        E::MaybeBadPassword(e) => match map_io_error(e) {
            // A decoder-level checksum failure is corruption, not a password
            // problem; keep it distinct when the library could only wrap it
            // as a read error.
            ArchiveError::CorruptArchive { detail } => ArchiveError::CorruptArchive { detail },
            _ => ArchiveError::WrongPassword,
        },
        E::ChecksumVerificationFailed => ArchiveError::CorruptArchive {
            detail: "7z checksum verification failed".into(),
        },
        E::NextHeaderCrcMismatch => ArchiveError::CorruptArchive {
            detail: "7z header CRC mismatch".into(),
        },
        E::UnsupportedCompressionMethod(_) => {
            ArchiveError::UnsupportedFeature("unsupported 7z compression method")
        }
        E::Unsupported(_) => ArchiveError::UnsupportedFeature("unsupported 7z feature"),
        E::MaxMemLimited { max_kb, actaul_kb } => ArchiveError::LimitExceeded(format!(
            "7z decoder needs {actaul_kb} KiB, limit is {max_kb} KiB"
        )),
        E::EntryLimitExceeded { max, actual } => ArchiveError::LimitExceeded(format!(
            "7z archive declares {actual} entries, limit is {max}"
        )),
        E::TotalSizeLimitExceeded { max, .. } => {
            ArchiveError::LimitExceeded(format!("7z archive exceeds size limit {max}"))
        }
        other => ArchiveError::CorruptArchive {
            detail: other.to_string(),
        },
    }
}

/// An `io::Error` produced by sevenz-rust2 may wrap a structured
/// `sevenz_rust2::Error` (checksum failure, limits, unsupported feature).
/// Recover that classification instead of flattening everything into
/// `ArchiveError::Io`.
fn map_io_error(e: std::io::Error) -> ArchiveError {
    use sevenz_rust2::Error as E;
    if let Some(inner) = e
        .get_ref()
        .and_then(|i| i.downcast_ref::<sevenz_rust2::Error>())
    {
        let mapped = match inner {
            E::ChecksumVerificationFailed => Some(ArchiveError::CorruptArchive {
                detail: "7z checksum verification failed".into(),
            }),
            E::NextHeaderCrcMismatch => Some(ArchiveError::CorruptArchive {
                detail: "7z header CRC mismatch".into(),
            }),
            E::MaxMemLimited { max_kb, actaul_kb } => Some(ArchiveError::LimitExceeded(format!(
                "7z decoder needs {actaul_kb} KiB, limit is {max_kb} KiB"
            ))),
            E::Unsupported(_) => {
                Some(ArchiveError::UnsupportedFeature("unsupported 7z feature"))
            }
            E::UnsupportedCompressionMethod(_) => Some(ArchiveError::UnsupportedFeature(
                "unsupported 7z compression method",
            )),
            E::PasswordRequired => Some(ArchiveError::PasswordRequired),
            E::UnsupportedVersion { .. } => {
                Some(ArchiveError::UnsupportedFeature("unsupported 7z version"))
            }
            E::BadSignature(_) => Some(ArchiveError::UnsupportedFormat),
            _ => None,
        };
        if let Some(mapped) = mapped {
            return mapped;
        }
    }
    ArchiveError::Io(e)
}
