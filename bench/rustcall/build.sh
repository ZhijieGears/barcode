#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../lang/rust"
cargo build --release --quiet
# Go 1.27 refuses archives in #cgo LDFLAGS that carry LLVM bitcode sections; the Rust standard library's objects do.
objcopy --remove-section=.llvmbc --remove-section=.llvmcmd target/release/libbarcode_rs.a ../../rustcall/libbarcode_rs.a
cargo build --release --quiet --lib --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/barcode_rs.wasm ../../rustcall/barcode_rs.wasm
