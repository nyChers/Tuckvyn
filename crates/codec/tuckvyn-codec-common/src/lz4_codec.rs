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
    // Decode every frame of the stream: the LZ4 frame format allows several
    // frames to be concatenated, and skippable frames (magic 0x184D2A50..=5F)
    // may carry arbitrary metadata that does not contribute output. Anything
    // else between frames (or trailing garbage) is corruption.
    let mut out = Vec::new();
    let mut rest = input;
    loop {
        if rest.is_empty() {
            return Ok(out);
        }
        if rest.len() >= 4 {
            let magic = u32::from_le_bytes([rest[0], rest[1], rest[2], rest[3]]);
            if (0x184D_2A50..=0x184D_2A5F).contains(&magic) {
                if rest.len() < 8 {
                    return Err(CodecError::corrupt(
                        "lz4 frame: truncated skippable frame header",
                    ));
                }
                let size = u32::from_le_bytes([rest[4], rest[5], rest[6], rest[7]]) as usize;
                let total = 8usize
                    .checked_add(size)
                    .filter(|total| *total <= rest.len())
                    .ok_or_else(|| CodecError::corrupt("lz4 frame: truncated skippable frame"))?;
                rest = &rest[total..];
                continue;
            }
        }
        let mut decoder = lz4_flex::frame::FrameDecoder::new(rest);
        decoder
            .read_to_end(&mut out)
            .map_err(|e| CodecError::corrupt(format!("lz4 frame: {e}")))?;
        // `FrameDecoder` reads exactly as many bytes as the frame occupies, so
        // the unconsumed tail is the start of the next frame.
        rest = decoder.into_inner();
    }
}

pub(crate) fn lz4_frame_decoder() -> Result<CodecDecoder, CodecError> {
    Ok(Box::new(BufferedDecoder::new(Box::new(
        lz4_frame_decompress,
    ))))
}
