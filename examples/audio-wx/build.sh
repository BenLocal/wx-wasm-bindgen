#!/usr/bin/env bash
# Build the Rust crate to wasm and generate the mini program bindings into miniprogram/pkg.
set -euo pipefail
cd "$(dirname "$0")"

# WXWebAssembly on iOS only accepts WebAssembly MVP modules. Build with only MVP features in
# our own code (and in wasm-bindgen, so its bindings don't use externref); wx-wasm-bindgen
# then lowers what the prebuilt std still uses with wasm-opt.
RUSTFLAGS="-C target-cpu=mvp -C target-feature=+mutable-globals" \
    cargo build --release --target wasm32-unknown-unknown --manifest-path crate/Cargo.toml
cargo run --release --manifest-path ../../Cargo.toml -- \
    --target web \
    --out-dir miniprogram/pkg \
    --remove-name-section \
    crate/target/wasm32-unknown-unknown/release/audio_wx.wasm
