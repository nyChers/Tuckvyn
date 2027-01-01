//! LZ4 block (with 4-byte little-endian uncompressed-size prefix) and LZ4
//! frame codecs backed by `lz4_flex`.

use std::io::{self, Read, Write};

use tuckvyn_codec::{CodecDecoder, CodecEncoder, CodecError};

use crate::stream::{BufferedDecoder, FinishInto, PushEncoder};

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
    Ok(Box::new(BufferedDecoder::new(Box::new(
        lz4_block_decompress,
    ))))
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

// `lz4_flex::frame::FrameDecoder` parses its frame header with several
// `read_exact` calls and is not resumable: if the reader yields `WouldBlock`
// in the middle of the header, the bytes already consumed are lost when the
// decoder is polled again. We therefore collect the complete frame and
// decode it in one go at `finish`.
fn lz4_frame_decompress(input: &[u8]) -> Result<Vec<u8>, CodecError> {
    let mut decoder = lz4_flex::frame::FrameDecoder::new(input);
    let mut out = Vec::new();
    decoder
        .read_to_end(&mut out)
        .map_err(|e| CodecError::corrupt(format!("lz4 frame: {e}")))?;
    Ok(out)
}

pub(crate) fn lz4_frame_decoder() -> Result<CodecDecoder, CodecError> {
    Ok(Box::new(BufferedDecoder::new(Box::new(
        lz4_frame_decompress,
    ))))
}
