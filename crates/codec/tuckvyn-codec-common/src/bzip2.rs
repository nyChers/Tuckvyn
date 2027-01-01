//! bzip2 codec backed by the `bzip2` crate.

use std::io::{self, Write};

use tuckvyn_codec::{CodecDecoder, CodecEncoder, CodecError};

use crate::stream::{FinishInto, OutputBuf, PushEncoder, SinkDecoder, SinkFinish, io_to_codec};

struct BzEncodeSink(bzip2::write::BzEncoder<Vec<u8>>);

impl Write for BzEncodeSink {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

impl FinishInto for BzEncodeSink {
    fn finish_into(self) -> Result<Vec<u8>, CodecError> {
        self.0
            .finish()
            .map_err(|e| CodecError::internal(format!("bzip2 encoder: {e}")))
    }
}

pub(crate) fn bzip2_encoder(level: u8) -> Result<CodecEncoder, CodecError> {
    let level = level.clamp(1, 9);
    let writer = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::new(level as u32));
    Ok(Box::new(PushEncoder::new(BzEncodeSink(writer))))
}

struct BzDecodeSink(bzip2::write::BzDecoder<OutputBuf>);

impl Write for BzDecodeSink {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

impl SinkFinish for BzDecodeSink {
    fn finish_sink(&mut self) -> Result<(), CodecError> {
        // `finish` validates the end-of-stream marker (UnexpectedEof when the
        // compressed input is truncated) and flushes the decoder pipeline.
        let _writer = self.0.finish().map_err(io_to_codec)?;
        Ok(())
    }
}

pub(crate) fn bzip2_decoder() -> Result<CodecDecoder, CodecError> {
    let out = OutputBuf::new();
    let sink = bzip2::write::BzDecoder::new(out.clone());
    Ok(Box::new(SinkDecoder::new(BzDecodeSink(sink), out)))
}
