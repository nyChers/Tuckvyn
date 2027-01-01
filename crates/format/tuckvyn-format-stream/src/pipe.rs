//! A gzip output pipeline that owns the non-`Send` deflate encoder on a
//! dedicated worker thread.
//!
//! `ArchiveWriter` must be `Send`, while the provider's encoder trait objects
//! are not. The worker thread creates, uses and drops the encoder entirely on
//! one thread; the writer handle only holds channels, so moving the writer
//! between threads is sound.

use std::fs::File;
use std::path::Path;
use std::sync::mpsc::{self, SyncSender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};

use tuckvyn_codec::{CodecProvider, DeflateLevel};
use tuckvyn_core::ArchiveError;

use crate::archive::GzipOut;

/// Byte counts of a finished gzip member.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GzipCounters {
    /// Plaintext bytes fed into the deflate stream.
    pub bytes_in: u64,
    /// Total gzip bytes written (header + deflate data + trailer).
    pub bytes_out: u64,
}

enum Job {
    Chunk(Vec<u8>, SyncSender<Result<(), ArchiveError>>),
    Finish(SyncSender<Result<GzipCounters, ArchiveError>>),
}

/// Streaming gzip writer producing the whole gzip member (header, deflate
/// data, CRC-32, ISIZE) into `path`.
pub struct GzipPipe {
    tx: Option<SyncSender<Job>>,
    handle: Option<JoinHandle<()>>,
    bytes_in: u64,
}

impl GzipPipe {
    /// Create `path`, write the gzip header and start accepting plaintext.
    pub fn open(
        path: &Path,
        codec: Arc<dyn CodecProvider>,
        level: DeflateLevel,
        mtime: Option<u32>,
    ) -> Result<Self, ArchiveError> {
        let file_path = path.to_path_buf();
        let (tx, rx) = mpsc::sync_channel::<Job>(2);
        let (ready_tx, ready_rx) = mpsc::channel::<Result<(), ArchiveError>>();
        let handle = thread::Builder::new()
            .name("tuckvyn-gzip".into())
            .spawn(move || {
                let file = match File::create(&file_path) {
                    Ok(f) => f,
                    Err(e) => {
                        let _ = ready_tx.send(Err(ArchiveError::Io(e)));
                        return;
                    }
                };
                let mut out = match GzipOut::new(file, codec.as_ref(), level, mtime) {
                    Ok(o) => {
                        let _ = ready_tx.send(Ok(()));
                        o
                    }
                    Err(e) => {
                        let _ = ready_tx.send(Err(e));
                        return;
                    }
                };
                for job in rx {
                    match job {
                        Job::Chunk(data, ack) => {
                            let r = out.write_plain(&data);
                            let _ = ack.send(r);
                        }
                        Job::Finish(ack) => {
                            let r = out.finish();
                            let r = r.map(|bytes_out| GzipCounters {
                                bytes_in: out.bytes_in,
                                bytes_out,
                            });
                            let _ = ack.send(r);
                            return;
                        }
                    }
                }
                // Sender dropped without Finish: the worker exits and leaves a
                // partial file behind, which the caller removes on abort.
            })
            .map_err(ArchiveError::Io)?;
        match ready_rx.recv() {
            Ok(Ok(())) => Ok(Self {
                tx: Some(tx),
                handle: Some(handle),
                bytes_in: 0,
            }),
            Ok(Err(e)) => {
                let _ = handle.join();
                Err(e)
            }
            Err(_) => {
                let _ = handle.join();
                Err(ArchiveError::internal("gzip worker exited unexpectedly"))
            }
        }
    }

    /// Feed plaintext; returns once the worker has processed it.
    pub fn write(&mut self, data: &[u8]) -> Result<(), ArchiveError> {
        if data.is_empty() {
            return Ok(());
        }
        const PIECE: usize = 256 * 1024;
        for piece in data.chunks(PIECE) {
            let (ack_tx, ack_rx) = mpsc::sync_channel::<Result<(), ArchiveError>>(0);
            let tx = self
                .tx
                .as_ref()
                .ok_or_else(|| ArchiveError::internal("gzip pipe is closed"))?;
            tx.send(Job::Chunk(piece.to_vec(), ack_tx))
                .map_err(|_| ArchiveError::internal("gzip worker stopped"))?;
            match ack_rx.recv() {
                Ok(r) => r?,
                Err(_) => return Err(ArchiveError::internal("gzip worker stopped")),
            }
            self.bytes_in += piece.len() as u64;
        }
        Ok(())
    }

    /// Finish the deflate stream, write the trailer and flush the file.
    pub fn finish(mut self) -> Result<GzipCounters, ArchiveError> {
        let tx = self
            .tx
            .take()
            .ok_or_else(|| ArchiveError::internal("gzip pipe is closed"))?;
        let (ack_tx, ack_rx) = mpsc::sync_channel::<Result<GzipCounters, ArchiveError>>(0);
        tx.send(Job::Finish(ack_tx))
            .map_err(|_| ArchiveError::internal("gzip worker stopped"))?;
        drop(tx);
        let res = ack_rx
            .recv()
            .map_err(|_| ArchiveError::internal("gzip worker stopped"))?;
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
        res
    }
}

impl Drop for GzipPipe {
    fn drop(&mut self) {
        // Closing the channel ends the worker loop; join so the file handle is
        // released before the caller removes the partial file.
        self.tx.take();
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}
