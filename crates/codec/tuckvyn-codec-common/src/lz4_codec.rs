//! LZ4 block (with 4-byte little-endian uncompressed-size prefix) and LZ4
//! frame codecs backed by `lz4_flex`.

use std::collections::VecDeque;
use std::io::{self, Read, Write};

use tuckvyn_codec::{CodecDecoder, CodecEncoder, CodecError, Decoder};

use crate::stream::{
    io_to_codec, pop_into, BufferedDecoder, FinishInto, InputQueue, PushEncoder,
};

// ----------------------------------------------------------------------------
// LZ4 block
// ----------------------------------------------------------------------------

struct Lz4BlockEncoder {
    input: Vec<u8>,
}

impl Write for Lz4BlockEncoder {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.input.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl FinishInto for Lz4BlockEncoder {
    fn finish_into(self) -> Result<Vec<u8>, CodecError> {
        Ok(lz4_flex::block::compress_prepend_size(&self.input))
    }
}

pub(crate) fn lz4_block_encoder() -> Result<CodecEncoder, CodecError> {
    Ok(Box::new(PushEncoder::new(Lz4BlockEncoder {
        input: Vec::new(),
    })))
}

fn lz4_block_decompress(input: &[u8]) -> Result<Vec<u8>, CodecError> {
    let (declared, payload) = lz4_flex::block::uncompressed_size(input)
        .map_err(|e| CodecError::corrupt(format!("lz4 block: {e}")))?;
    // LZ4 block expansion is bounded by 255 output bytes per input byte (the
    // 0xFF extension bytes of match lengths). Rejecting sizes beyond that
    // bound keeps a malicious declared size from forcing a huge allocation.
    let max_reasonable = payload.len().saturating_mul(255).saturating_add(64);
    if declared > max_reasonable {
        return Err(CodecError::corrupt(format!(
            "lz4 block: declared uncompressed size {declared} is impossible for {} compressed bytes",
            payload.len()
        )));
    }
    let mut out = vec![0u8; declared];
    let n = lz4_flex::block::decompress_into(payload, &mut out)
        .map_err(|e| CodecError::corrupt(format!("lz4 block: {e}")))?;
    out.truncate(n);
    Ok(out)
}

pub(crate) fn lz4_block_decoder() -> Result<CodecDecoder, CodecError> {
    Ok(Box::new(BufferedDecoder::new(Box::new(lz4_block_decompress))))
}

// ----------------------------------------------------------------------------
// LZ4 frame
// ----------------------------------------------------------------------------

struct Lz4FrameEncoder(lz4_flex::frame::FrameEncoder<Vec<u8>>);

impl Write for Lz4FrameEncoder {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

impl FinishInto for Lz4FrameEncoder {
    fn finish_into(self) -> Result<Vec<u8>, CodecError> {
        self.0
            .finish()
            .map_err(|e| CodecError::internal(format!("lz4 frame encoder: {e}")))
    }
}

pub(crate) fn lz4_frame_encoder() -> Result<CodecEncoder, CodecError> {
    Ok(Box::new(PushEncoder::new(Lz4FrameEncoder(
        lz4_flex::frame::FrameEncoder::new(Vec::new()),
    ))))
}

struct Lz4FrameDecoder {
    queue: InputQueue,
    inner: lz4_flex::frame::FrameDecoder<crate::stream::QueueReader>,
    out: VecDeque<u8>,
    scratch: Vec<u8>,
    ended: bool,
    finished: bool,
    failed: bool,
    pending_error: Option<CodecError>,
}

impl Lz4FrameDecoder {
    fn new() -> Self {
        let queue = InputQueue::new();
        let reader = queue.reader();
        let inner = lz4_flex::frame::FrameDecoder::new(reader);
        Self {
            queue,
            inner,
            out: VecDeque::new(),
            scratch: vec![0u8; 64 * 1024],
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

    /// Pulls available output. Returns `true` when more input is needed.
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
                Ok(n) => self.out.extend(self.scratch[..n].iter().copied()),
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => return true,
                Err(e) => {
                    self.fail(io_to_codec(e));
                    return false;
                }
            }
        }
    }
}

impl Write for Lz4FrameDecoder {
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

impl Read for Lz4FrameDecoder {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.failed {
            let msg = self
                .pending_error
                .as_ref()
                .map(|e| e.to_string())
                .unwrap_or_else(|| "lz4 frame stream failed".to_owned());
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
                .unwrap_or_else(|| "lz4 frame stream failed".to_owned());
            return Err(io::Error::new(io::ErrorKind::InvalidData, msg));
        }
        Ok(pop_into(&mut self.out, buf))
    }
}

impl Decoder for Lz4FrameDecoder {
    fn finish(&mut self) -> Result<(), CodecError> {
        if self.failed {
            return Err(self
                .pending_error
                .take()
                .unwrap_or_else(|| CodecError::corrupt("lz4 frame stream failed")));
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
                "lz4 frame: stream is truncated (end of frame not reached)",
            ));
            return Err(self
                .pending_error
                .take()
                .unwrap_or_else(|| CodecError::corrupt("lz4 frame: truncated stream")));
        }
        Ok(())
    }
}

pub(crate) fn lz4_frame_decoder() -> Result<CodecDecoder, CodecError> {
    Ok(Box::new(Lz4FrameDecoder::new()))
}
