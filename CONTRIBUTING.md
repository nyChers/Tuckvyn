# Contributing to Tuckvyn

## Environment (Windows dev machine)

`powershell
. .\scripts\rust-env.ps1   # RUSTUP_HOME/CARGO_HOME under D:\\rust, proxy for crates.io
cargo test --workspace
`

MSRV: Rust 1.93 (dev machine uses 1.101). Edition 2024, resolver 3.

## Variants

- High-performance (default): cargo build -p tuckvyn-cli (links mode-hp).
- Pure Rust: cargo build -p tuckvyn-cli --no-default-features --features mode-rust.
- mode-hp and mode-rust are mutually exclusive; **never** use --all-features.

## Layering rules (see docs/design/02, 06, 09)

- 	uckvyn-core + 	uckvyn-codec are the stable contracts. Do not add algorithm or format
  dependencies to them.
- 	uckvyn-format-* only depend on 	uckvyn-codec (the API) and receive &dyn CodecProvider
  by injection from 	uckvyn-app. No compression crate may be referenced there.
- 	uckvyn-app is the only product crate that depends on 	uckvyn-codec-suite.
- 	uckvyn-cli and pps/tuckvyn-desktop only depend on 	uckvyn-app. CPUI types stay in
  pps/tuckvyn-desktop.
- 	uckvyn-codec-common must stay free of C bindings; only 	uckvyn-codec-hp may add C
  accelerators (libdeflate, zstd C).

## Branching

- main: releases only, merged from dev by the Lead.
- dev: integration branch.
- dev-impl-a/b/c: implementation branches, reviewed before merge into dev.
- docs/*: research and design branches.

## Commit messages

Conventional commits (eat:, ix:, 	est:, docs:, chore:), scoped by crate when useful.