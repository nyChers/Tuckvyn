//! Push/pull stream adapters shared by all common codec implementations.
//!
//! The codec contract wires a [`Decoder`] as `Write` compressed input and
//! `Read` plaintext output, and an [`Encoder`] as `Write` plaintext input and
//! `Read` compressed output. The helpers here adapt the classic pull-based
//! sinks/writers of the underlying crates to that push/pull shape:
//!
//! * [`SinkDecoder`] wraps a `Write` sink that decompresses into an inner
//!   writer (e.g. `flate2::write::DeflateDecoder`), sharing an [`OutputBuf`]
//!   between the sink and the `Read` side.
//! * [`PushEncoder`] wraps an encoding writer whose `finish` consumes it.
//! * [`BufferedDecoder`] collects compressed input until `finish` and then
//!   decodes it in one go (for formats whose decoders only offer a `Read`
//!   interface over a complete buffer).
//! * [`QueueReader`] lets a pull-based `Read` decoder consume bytes pushed by
//!   `Write` while returning `WouldBlock` when it needs more input.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::io::{self, Read, Write};
use std::rc::Rc;

use tuckvyn_codec::{CodecError, Decoder, Encoder};

/// Maps an I/O error coming out of a codec backend to a [`CodecError`].
///
/// Data-format violations (truncated or malformed streams) are reported by the
/// backends as `UnexpectedEof`, `InvalidData` or `InvalidInput`; those are
/// corruption. Everything else (for instance the `io::Error` wrapped inside
/// `CodecError::Io` by the caller) is passed through unchanged.
pub fn io_to_codec(e: io::Error) -> CodecError {
    match e.kind() {
        io::ErrorKind::UnexpectedEof | io::ErrorKind::InvalidData | io::ErrorKind::InvalidInput => {
            CodecError::corrupt(e.to_string())
        }
        _ => CodecError::Io(e),
    }
}

/// Converts a [`CodecError`] into an `io::Error` for `Write` implementations.
pub fn codec_to_io(e: CodecError) -> io::Error {
    match e {
        CodecError::Io(e) => e,
        other => io::Error::new(io::ErrorKind::InvalidData, other.to_string()),
    }
}

/// Drains `out` into `buf` and returns the number of bytes moved.
pub fn pop_into(out: &mut VecDeque<u8>, buf: &mut [u8]) -> usize {
    let n = out.len().min(buf.len());
    for slot in buf.iter_mut().take(n) {
        *slot = out.pop_front().expect("length checked above");
    }
    n
}

/// An output buffer shared between a `Write` sink and the `Read` side of a
/// decoder. Writing appends; reading drains from the front.
#[derive(Clone, Default)]
pub struct OutputBuf {
    inner: Rc<RefCell<VecDeque<u8>>>,
}

impl OutputBuf {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&self) {
        self.inner.borrow_mut().clear();
    }

    pub fn read_into(&self, buf: &mut [u8]) -> usize {
        let mut q = self.inner.borrow_mut();
        pop_into(&mut q, buf)
    }
}

impl Write for OutputBuf {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.inner.borrow_mut().extend(buf.iter().copied());
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// A `Write` sink that can finalise its stream (for example
/// `flate2::write::DeflateDecoder::finish`).
pub trait SinkFinish: Write {
    /// Must validate that the stream ended cleanly and flush any pending
    /// output into the sink writer.
    fn finish_sink(&mut self) -> Result<(), CodecError>;
}

/// Decoder built on a `Write` sink that decompresses into an [`OutputBuf`].
pub struct SinkDecoder<T: SinkFinish> {
    inner: T,
    out: OutputBuf,
    finished: bool,
    failed: bool,
}

impl<T: SinkFinish> SinkDecoder<T> {
    pub fn new(inner: T, out: OutputBuf) -> Self {
        Self {
            inner,
            out,
            finished: false,
            failed: false,
        }
    }
}

impl<T: SinkFinish> Write for SinkDecoder<T> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.failed {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "decoder already failed",
            ));
        }
        if self.finished {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "write after finish",
            ));
        }
        self.inner.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        if self.finished || self.failed {
            return Ok(());
        }
        self.inner.flush()
    }
}

impl<T: SinkFinish> Read for SinkDecoder<T> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.failed {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "decoder stream is unusable after a failed finish",
            ));
        }
        Ok(self.out.read_into(buf))
    }
}

impl<T: SinkFinish> Decoder for SinkDecoder<T> {
    fn finish(&mut self) -> Result<(), CodecError> {
        if self.failed {
            return Err(CodecError::corrupt(
                "decoder stream is unusable after a failed finish",
            ));
        }
        if self.finished {
            return Ok(());
        }
        self.finished = true;
        if let Err(e) = self.inner.finish_sink() {
            self.failed = true;
            self.out.clear();
            return Err(e);
        }
        Ok(())
    }
}

/// An encoding sink whose `finish` consumes it and returns the compressed
/// bytes produced from its internal buffer.
pub trait FinishInto: Write + Sized {
    fn finish_into(self) -> Result<Vec<u8>, CodecError>;
}

/// Encoder built on an encoding writer that produces its output on
/// `finish_into`.
pub struct PushEncoder<T: FinishInto> {
    inner: Option<T>,
    out: VecDeque<u8>,
    finished: bool,
    failed: bool,
}

impl<T: FinishInto> PushEncoder<T> {
    pub fn new(inner: T) -> Self {
        Self {
            inner: Some(inner),
            out: VecDeque::new(),
            finished: false,
            failed: false,
        }
    }
}

impl<T: FinishInto> Write for PushEncoder<T> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.failed {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "encoder already failed",
            ));
        }
        match &mut self.inner {
            Some(inner) => inner.write(buf),
            None => Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "write after finish",
            )),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match &mut self.inner {
            Some(inner) => inner.flush(),
            None => Ok(()),
        }
    }
}

impl<T: FinishInto> Read for PushEncoder<T> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.failed {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "encoder stream is unusable after a failed finish",
            ));
        }
        Ok(pop_into(&mut self.out, buf))
    }
}

impl<T: FinishInto> Encoder for PushEncoder<T> {
    fn finish(&mut self) -> Result<(), CodecError> {
        if self.failed {
            return Err(CodecError::corrupt(
                "encoder stream is unusable after a failed finish",
            ));
        }
        if self.finished {
            return Ok(());
        }
        let inner = self
            .inner
            .take()
            .ok_or_else(|| CodecError::internal("encoder finish called without an encoder"))?;
        match inner.finish_into() {
            Ok(bytes) => {
                self.out.extend(bytes);
                self.finished = true;
                Ok(())
            }
            Err(e) => {
                self.failed = true;
                Err(e)
            }
        }
    }
}

/// A decoder that collects compressed input until `finish` and then decodes
/// the whole buffer at once.
pub struct BufferedDecoder {
    input: Vec<u8>,
    out: VecDeque<u8>,
    finish_fn: Option<FinishFn>,
    finished: bool,
    failed: bool,
}

impl BufferedDecoder {
    pub fn new(finish_fn: FinishFn) -> Self {
        Self {
            input: Vec::new(),
            out: VecDeque::new(),
            finish_fn: Some(finish_fn),
            finished: false,
            failed: false,
        }
    }
}

impl Write for BufferedDecoder {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.failed || self.finished {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "write after finish",
            ));
        }
        self.input.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Read for BufferedDecoder {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.failed {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "decoder stream is unusable after a failed finish",
            ));
        }
        Ok(pop_into(&mut self.out, buf))
    }
}

impl Decoder for BufferedDecoder {
    fn finish(&mut self) -> Result<(), CodecError> {
        if self.failed {
            return Err(CodecError::corrupt(
                "decoder stream is unusable after a failed finish",
            ));
        }
        if self.finished {
            return Ok(());
        }
        self.finished = true;
        let f = match self.finish_fn.take() {
            Some(f) => f,
            None => return Ok(()),
        };
        let input = std::mem::take(&mut self.input);
        match f(&input) {
            Ok(bytes) => {
                self.out.extend(bytes);
                Ok(())
            }
            Err(e) => {
                self.failed = true;
                self.out.clear();
                Err(e)
            }
        }
    }
}

/// Shared queue that lets a pull-based `Read` decoder consume bytes pushed by
/// the `Write` side of a decoder.
#[derive(Clone, Default)]
pub struct InputQueue {
    inner: Rc<RefCell<QueueState>>,
}

#[derive(Default)]
struct QueueState {
    buf: VecDeque<u8>,
    closed: bool,
    failed: bool,
}

impl InputQueue {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&self, data: &[u8]) {
        self.inner.borrow_mut().buf.extend(data.iter().copied());
    }

    pub fn close(&self) {
        self.inner.borrow_mut().closed = true;
    }

    pub fn reader(&self) -> QueueReader {
        QueueReader {
            inner: self.inner.clone(),
        }
    }
}

/// `Read` view over an [`InputQueue`]. Returns `WouldBlock` while the queue is
/// open but empty, and `Ok(0)` after it has been closed and drained.
pub struct QueueReader {
    inner: Rc<RefCell<QueueState>>,
}

impl Read for QueueReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let mut state = self.inner.borrow_mut();
        if state.failed {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "codec input failed",
            ));
        }
        // While the queue is still open, a read must be all-or-nothing: a
        // short read followed by WouldBlock makes `read_exact`-based pull
        // decoders (e.g. lz4_flex's frame decoder) lose the bytes they already
        // consumed. Wait for the full requested buffer instead; once the
        // producer calls `finish` the queue is closed and partial reads (and
        // finally 0) are returned normally.
        if !state.closed && state.buf.len() < buf.len() {
            return Err(io::Error::new(
                io::ErrorKind::WouldBlock,
                "codec input is not available yet",
            ));
        }
        if state.buf.is_empty() {
            // Closed and drained.
            return Ok(0);
        }
        let n = state.buf.len().min(buf.len());
        for slot in buf.iter_mut().take(n) {
            *slot = state.buf.pop_front().expect("length checked above");
        }
        Ok(n)
    }
}

/// Callback that finalises a buffered decode and returns the remaining bytes.
type FinishFn = Box<dyn FnOnce(&[u8]) -> Result<Vec<u8>, CodecError>>;
