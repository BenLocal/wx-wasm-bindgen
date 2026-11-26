#!/usr/bin/env bash
# Build the Rust crate to wasm and generate the mini program bindings into miniprogram/pkg.
set -euo pipefail
cd "$(dirname "$0")"

# wasm32v1-none only uses WebAssembly MVP features, which WXWebAssembly on iOS requires.
cargo build --release --target wasm32v1-none --manifest-path crate/Cargo.toml
cargo run --release --manifest-path ../../Cargo.toml -- \
    --target web \
    --out-dir miniprogram/pkg \
    crate/target/wasm32v1-none/release/hello_wx.wasm
