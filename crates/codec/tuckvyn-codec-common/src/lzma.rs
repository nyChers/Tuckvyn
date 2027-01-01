//! LZMA2 (raw `.lzma2` stream) and XZ (`xz` container) codecs backed by
//! `lzma-rust2`.

use std::collections::VecDeque;
use std::io::{self, Read, Write};

use lzma_rust2::{
    Action, Lzma2Options, Lzma2Stream, Lzma2Writer, Status, StreamResult, XzOptions, XzStream,
    XzWriter,
};

use tuckvyn_codec::{
    CodecDecoder, CodecEncoder, CodecError, Decoder, Lzma2Opts, Lzma2Props, XzOpts,
};

use crate::stream::{FinishInto, PushEncoder, pop_into};

fn map_err(e: std::io::Error) -> CodecError {
    CodecError::corrupt(format!("lzma: {e}"))
}

// ----------------------------------------------------------------------------
// Encoders
// ----------------------------------------------------------------------------

struct Lzma2Sink(Lzma2Writer<Vec<u8>>);

impl Write for Lzma2Sink {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

impl FinishInto for Lzma2Sink {
    fn finish_into(self) -> Result<Vec<u8>, CodecError> {
        self.0
            .finish()
            .map_err(|e| CodecError::internal(format!("lzma2 encoder: {e:?}")))
    }
}

struct XzSink(XzWriter<Vec<u8>>);

impl Write for XzSink {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

impl FinishInto for XzSink {
    fn finish_into(self) -> Result<Vec<u8>, CodecError> {
        self.0
            .finish()
            .map_err(|e| CodecError::internal(format!("xz encoder: {e:?}")))
    }
}

pub(crate) fn lzma2_encoder(opts: Lzma2Opts) -> Result<CodecEncoder, CodecError> {
    let mut options = Lzma2Options::with_preset(opts.preset);
    if let Some(dict_size) = opts.dict_size {
        options.lzma_options.dict_size = dict_size;
    }
    let writer = Lzma2Writer::new(Vec::new(), options);
    Ok(Box::new(PushEncoder::new(Lzma2Sink(writer))))
}

pub(crate) fn xz_encoder(opts: XzOpts) -> Result<CodecEncoder, CodecError> {
    let options = XzOptions::with_preset(opts.preset);
    let writer = XzWriter::new(Vec::new(), options)
        .map_err(|e| CodecError::internal(format!("xz encoder init: {e:?}")))?;
    Ok(Box::new(PushEncoder::new(XzSink(writer))))
}

// ----------------------------------------------------------------------------
// Decoders
// ----------------------------------------------------------------------------

#[allow(clippy::large_enum_variant)]
enum StreamKind {
    Lzma2(Lzma2Stream),
    Xz(XzStream),
}

impl StreamKind {
    fn process(
        &mut self,
        input: &[u8],
        output: &mut [u8],
        action: Action,
    ) -> Result<StreamResult, std::io::Error> {
        match self {
            StreamKind::Lzma2(s) => s.process(input, output, action),
            StreamKind::Xz(s) => s.process(input, output, action),
        }
    }
}

/// Push/pull decoder over the incremental `process` API of `lzma-rust2`.
struct StreamDecoder {
    stream: StreamKind,
    input: VecDeque<u8>,
    out: VecDeque<u8>,
    scratch: Vec<u8>,
    /// `Some` once the stream reported `StreamEnd`; used for trailing-data
    /// validation.
    ended: bool,
    finished: bool,
    failed: bool,
    /// Error captured during `write` to surface from `finish` / `read`.
    pending_error: Option<CodecError>,
    /// Whether trailing bytes after the end of the stream are tolerated (the
    /// `.xz` format allows zero padding and concatenated streams).
    allow_trailing: bool,
}

const SCRATCH_LEN: usize = 64 * 1024;

impl StreamDecoder {
    fn new(stream: StreamKind, allow_trailing: bool) -> Self {
        Self {
            stream,
            input: VecDeque::new(),
            out: VecDeque::new(),
            scratch: vec![0u8; SCRATCH_LEN],
            ended: false,
            finished: false,
            failed: false,
            pending_error: None,
            allow_trailing,
        }
    }

    fn fail(&mut self, e: CodecError) {
        self.failed = true;
        self.out.clear();
        self.pending_error = Some(e);
    }

    /// Runs the incremental decoder. With `finish = false`, processes whatever
    /// input is buffered and stops when more input is needed. With
    /// `finish = true`, signals end-of-input and requires a clean stream end.
    fn pump(&mut self, finish: bool) {
        if self.failed {
            return;
        }
        loop {
            let (input, consumed) = {
                // Copy the currently buffered input into a contiguous slice.
                let (front, _) = self.input.as_slices();
                (front.to_vec(), 0usize)
            };
            let _ = consumed;
            let action = if finish && input.is_empty() {
                Action::Finish
            } else {
                Action::Run
            };
            let result = self.stream.process(&input, &mut self.scratch, action);
            match result {
                Ok(res) => {
                    self.input.drain(..res.bytes_consumed);
                    if res.bytes_produced > 0 {
                        self.out
                            .extend(self.scratch[..res.bytes_produced].iter().copied());
                    }
                    match res.status {
                        Status::StreamEnd => {
                            self.ended = true;
                            if !self.input.is_empty() && !self.allow_trailing {
                                let trailing = self.input.len();
                                self.input.clear();
                                self.fail(CodecError::corrupt(format!(
                                    "lzma2: {trailing} trailing byte(s) after the end of the stream"
                                )));
                            }
                            break;
                        }
                        Status::Ok => {
                            if res.bytes_consumed == 0 && res.bytes_produced == 0 {
                                if finish {
                                    // No input left, no output possible, yet
                                    // the stream did not end: truncated input.
                                    self.fail(CodecError::corrupt(
                                        "lzma: stream is truncated (end marker not reached)",
                                    ));
                                }
                                break;
                            }
                            // Keep looping: there may still be buffered input
                            // or more output to drain.
                        }
                    }
                }
                Err(e) => {
                    if finish {
                        self.fail(map_err(e));
                    } else {
                        // A finish-only error (basically truncation) can't
                        // happen with Action::Run; treat any decode error as
                        // corruption immediately.
                        self.fail(map_err(e));
                    }
                    break;
                }
            }
        }
    }
}

impl Write for StreamDecoder {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.finished {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "write after finish",
            ));
        }
        if self.failed {
            // Swallow further input; the error is reported on read/finish.
            return Ok(buf.len());
        }
        if self.ended {
            if self.allow_trailing {
                return Ok(buf.len());
            }
            // Bytes after stream end: report through finish.
            self.input.extend(buf.iter().copied());
            return Ok(buf.len());
        }
        self.input.extend(buf.iter().copied());
        self.pump(false);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Read for StreamDecoder {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.failed {
            let msg = self
                .pending_error
                .as_ref()
                .map(|e| e.to_string())
                .unwrap_or_else(|| "lzma stream failed".to_owned());
            return Err(io::Error::new(io::ErrorKind::InvalidData, msg));
        }
        if self.out.is_empty() && !self.finished && !self.ended {
            self.pump(false);
            if self.failed {
                let msg = self
                    .pending_error
                    .as_ref()
                    .map(|e| e.to_string())
                    .unwrap_or_else(|| "lzma stream failed".to_owned());
                return Err(io::Error::new(io::ErrorKind::InvalidData, msg));
            }
        }
        Ok(pop_into(&mut self.out, buf))
    }
}

impl Decoder for StreamDecoder {
    fn finish(&mut self) -> Result<(), CodecError> {
        if self.failed {
            return Err(self
                .pending_error
                .take()
                .unwrap_or_else(|| CodecError::corrupt("lzma stream failed")));
        }
        if self.finished {
            return Ok(());
        }
        self.finished = true;
        if !self.ended {
            self.pump(true);
        }
        if let Some(e) = self.pending_error.take() {
            return Err(e);
        }
        if !self.ended {
            self.fail(CodecError::corrupt(
                "lzma: stream is truncated (end marker not reached)",
            ));
            return Err(self
                .pending_error
                .take()
                .unwrap_or_else(|| CodecError::corrupt("lzma: truncated stream")));
        }
        Ok(())
    }
}

pub(crate) fn lzma2_decoder(props: Lzma2Props) -> Result<CodecDecoder, CodecError> {
    let dict_size = props.dict_size.unwrap_or(16 * 1024 * 1024);
    let stream = StreamKind::Lzma2(Lzma2Stream::new(dict_size));
    Ok(Box::new(StreamDecoder::new(stream, false)))
}

pub(crate) fn xz_decoder() -> Result<CodecDecoder, CodecError> {
    let stream = StreamKind::Xz(XzStream::new(true));
    Ok(Box::new(StreamDecoder::new(stream, true)))
}
