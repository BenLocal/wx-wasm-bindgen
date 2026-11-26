#!/usr/bin/env bash
# Build the Rust crate to wasm and generate the mini program bindings into miniprogram/pkg.
set -euo pipefail
cd "$(dirname "$0")"

cargo build --release --target wasm32-unknown-unknown --manifest-path crate/Cargo.toml
cargo run --release --manifest-path ../../Cargo.toml -- \
    --target web \
    --out-dir miniprogram/pkg \
    crate/target/wasm32-unknown-unknown/release/hello_wx.wasm
