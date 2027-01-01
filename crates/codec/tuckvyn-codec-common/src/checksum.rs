//! CRC-32 / CRC-32C / Adler-32 checksum operations.

use tuckvyn_codec::{ChecksumOps, Crc32Hasher};

struct Crc32HasherImpl(crc32fast::Hasher);

impl Crc32Hasher for Crc32HasherImpl {
    fn update(&mut self, data: &[u8]) {
        self.0.update(data);
    }

    fn finalize(&self) -> u32 {
        self.0.clone().finalize()
    }
}

struct ChecksumOpsImpl;

static CHECKSUM_OPS: ChecksumOpsImpl = ChecksumOpsImpl;

pub(crate) fn checksum_ops() -> &'static dyn ChecksumOps {
    &CHECKSUM_OPS
}

impl ChecksumOps for ChecksumOpsImpl {
    fn crc32(&self, data: &[u8]) -> u32 {
        crc32fast::hash(data)
    }

    fn crc32_update(&self, state: u32, data: &[u8]) -> u32 {
        let mut hasher = crc32fast::Hasher::new_with_initial(state);
        hasher.update(data);
        hasher.finalize()
    }

    fn adler32(&self, data: &[u8]) -> u32 {
        adler2::adler32_slice(data)
    }

    fn crc32_new(&self) -> Box<dyn Crc32Hasher> {
        Box::new(Crc32HasherImpl(crc32fast::Hasher::new()))
    }
}
