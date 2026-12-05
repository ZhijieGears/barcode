#!/bin/sh
# gearbench's native command for anyd: export the reading inputs, then time the part given as $1.
set -eu
go run ../readexport target/inputs >&2
cargo build --release --quiet
exec target/release/anyd-read target/inputs "$1"
