//! Brotli codec backed by the pure-Rust `brotli` crate.

use std::collections::VecDeque;
use std::io::{self, Read, Write};

use tuckvyn_codec::{CodecDecoder, CodecEncoder, CodecError, Decoder};

use crate::stream::{FinishInto, InputQueue, PushEncoder, QueueReader, io_to_codec, pop_into};

const WINDOW_BITS: u32 = 22;
const BUFFER_SIZE: usize = 64 * 1024;

struct BrotliEncodeSink(brotli::CompressorWriter<Vec<u8>>);

impl Write for BrotliEncodeSink {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

impl FinishInto for BrotliEncodeSink {
    fn finish_into(self) -> Result<Vec<u8>, CodecError> {
        self.0
            .finish()
            .map_err(|e| CodecError::internal(format!("brotli encoder: {e}")))
    }
}

pub(crate) fn brotli_encoder(quality: u8) -> Result<CodecEncoder, CodecError> {
    let quality = u32::from(quality.min(11));
    let writer = brotli::CompressorWriter::new(Vec::new(), BUFFER_SIZE, quality, WINDOW_BITS);
    Ok(Box::new(PushEncoder::new(BrotliEncodeSink(writer))))
}

/// Decoder built on `brotli::Decompressor` reading from a pushed input queue.
struct BrotliDecoder {
    queue: InputQueue,
    inner: brotli::Decompressor<QueueReader>,
    out: VecDeque<u8>,
    scratch: Vec<u8>,
    ended: bool,
    finished: bool,
    failed: bool,
    pending_error: Option<CodecError>,
}

impl BrotliDecoder {
    fn new() -> Self {
        let queue = InputQueue::new();
        let reader = queue.reader();
        let inner = brotli::Decompressor::new(reader, BUFFER_SIZE);
        Self {
            queue,
            inner,
            out: VecDeque::new(),
            scratch: vec![0u8; BUFFER_SIZE],
            ended: false,
            finished: false,
            failed: false,
            pending_error: None,
        }
    }

    fn fail(&mut self, e: CodecError) {
        self.failed = true;
        self.out.clear();
        self.pending_error = Some(e);
    }

    /// Pulls available output from the decoder. Returns `true` when the
    /// decoder needs more input (temporarily) and `false` once it reached the
    /// end of the stream (or failed).
    fn pump(&mut self) -> bool {
        if self.failed || self.ended {
            return false;
        }
        loop {
            match self.inner.read(&mut self.scratch) {
                Ok(0) => {
                    self.ended = true;
                    return false;
                }
                Ok(n) => {
                    self.out.extend(self.scratch[..n].iter().copied());
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    return true;
                }
                Err(e) => {
                    self.fail(io_to_codec(e));
                    return false;
                }
            }
        }
    }
}

impl Write for BrotliDecoder {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.finished {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "write after finish",
            ));
        }
        if self.failed || self.ended {
            return Ok(buf.len());
        }
        self.queue.push(buf);
        self.pump();
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Read for BrotliDecoder {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.failed {
            let msg = self
                .pending_error
                .as_ref()
                .map(|e| e.to_string())
                .unwrap_or_else(|| "brotli stream failed".to_owned());
            return Err(io::Error::new(io::ErrorKind::InvalidData, msg));
        }
        if self.out.is_empty() && !self.ended {
            self.pump();
        }
        if self.failed {
            let msg = self
                .pending_error
                .as_ref()
                .map(|e| e.to_string())
                .unwrap_or_else(|| "brotli stream failed".to_owned());
            return Err(io::Error::new(io::ErrorKind::InvalidData, msg));
        }
        Ok(pop_into(&mut self.out, buf))
    }
}

impl Decoder for BrotliDecoder {
    fn finish(&mut self) -> Result<(), CodecError> {
        if self.failed {
            return Err(self
                .pending_error
                .take()
                .unwrap_or_else(|| CodecError::corrupt("brotli stream failed")));
        }
        if self.finished {
            return Ok(());
        }
        self.finished = true;
        self.queue.close();
        if !self.ended {
            self.pump();
        }
        if let Some(e) = self.pending_error.take() {
            return Err(e);
        }
        if !self.ended {
            self.fail(CodecError::corrupt(
                "brotli: stream is truncated (end of stream not reached)",
            ));
            return Err(self
                .pending_error
                .take()
                .unwrap_or_else(|| CodecError::corrupt("brotli: truncated stream")));
        }
        Ok(())
    }
}

pub(crate) fn brotli_decoder() -> Result<CodecDecoder, CodecError> {
    Ok(Box::new(BrotliDecoder::new()))
}
