//! 7z reader/writer built on `sevenz-rust2` (the single permitted third-party
//! compression dependency of Tuckvyn).
//!
//! Write side: Store (COPY) and LZMA2, optionally AES-256 data encryption
//! (header stays readable so the entry list can be shown without a password;
//! the reader also opens header-encrypted archives).
//! Read side: everything `sevenz-rust2` decodes with its default features
//! (LZMA/LZMA2/COPY, BZIP2, PPMd, BCJ/DELTA filters, AES-256).

mod error;
mod password;
mod reader;
mod writer;

pub use reader::SevenZFormat;
