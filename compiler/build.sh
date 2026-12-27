#!/bin/sh
set -eu
cd "$(dirname "$0")"
sysroot=$(rustc --print sysroot)
export CIRCUIT_VERSION="$(rustc -vV)"
export CIRCUIT_SYSROOT="$sysroot"
export RUSTC_BOOTSTRAP=circuit_rustc
export RUSTFLAGS="-L native=$sysroot/lib -C link-arg=-Wl,-rpath,$sysroot/lib"
cargo build --locked --release "$@"
