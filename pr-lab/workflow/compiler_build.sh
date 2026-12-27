#!/bin/bash
set -euo pipefail
root=$PWD
mode=build
if [[ ${1:-} == --list ]]; then
 mode=list
 if [[ $# -gt 2 ]]; then exit 1; fi
elif [[ $# != 0 ]]; then
 echo 'Usage: compiler_build.sh [--list]' >&2
 exit 1
fi
if [[ $mode == list && $# == 2 ]]; then
 host=$2
else
 host=$(rustc -vV | awk '/host:/ {print $2}')
fi
if [[ -z $host ]]; then
 echo 'Could not determine the Rust host triple.' >&2
 exit 1
fi
arm=thumbv7em-none-eabihf
if [[ $mode == build ]]; then
 if [[ $(uname -s) != Darwin ]] || ! command -v sandbox-exec >/dev/null; then
  echo 'The build matrix requires macOS and sandbox-exec.' >&2
  exit 1
 fi
 work=${CIRCUIT_LAB:-$root/.tools/compiler-build}
 if [[ $work != /* || -e "$work" ]]; then
  echo 'Set CIRCUIT_LAB to a new absolute output directory.' >&2
  exit 1
 fi
 driver=$root/compiler/target/release/circuit-rustc
 if [[ ! -x $driver ]]; then
  echo 'Build the driver with compiler/build.sh first.' >&2
  exit 1
 fi
 mkdir -p "$work/tmp"
 export TMPDIR=$work/tmp
 export CARGO_BUILD_JOBS=4 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
 export RUSTC_WORKSPACE_WRAPPER=$driver
 printf 'pub fn preflight(x: u8) -> u8 { x }\n' > "$work/tmp/preflight.rs"
 if ! CIRCUIT_FACTS="$work/tmp" "$driver" "$(command -v rustc)" --crate-name circuit_preflight --crate-type lib --emit metadata -o "$work/tmp/preflight.rmeta" "$work/tmp/preflight.rs" > "$work/tmp/preflight.log" 2>&1; then
  echo "Driver and active rustc do not work together. Rebuild with compiler/build.sh. See $work/tmp/preflight.log" >&2
  exit 1
 fi
fi
failed=0
if [[ $mode == build ]]; then
profile="(version 1)(allow default)(deny network*)(deny file-write* (require-all (require-not (subpath \"$work\"))(require-not (subpath \"$HOME/.cargo\"))(require-not (subpath \"/private/tmp\"))(require-not (subpath \"${TMPDIR%/}\"))(require-not (literal \"/dev/null\"))))(deny file-read* (subpath \"$HOME/.codex\")(subpath \"$HOME/.ssh\")(subpath \"$HOME/.aws\"))"
fi
relative_path(){
 local n=$1 package=$2 config=$3 side=$4
 if [[ $package == . ]]; then
  echo "$n/$config/$side"
 else
  echo "$n/$package/$config/$side"
 fi
}
pair(){
 local n=$1 package=$2 target=$3 features=$4 side
 shift 4
 local config=$target-${features:-default}
 if [[ $1 == --tests ]]; then config=$config-tests; fi
 if [[ $mode == list ]]; then
  for side in base head; do
   relative_path "$n" "$package" "$config" "$side"
  done
  return
 fi
 for side in base head; do
  export CARGO_TARGET_DIR=$work/target-$n-$side
  local manifest=$root/.tools/compiler-sources/$n/$side/$package/Cargo.toml
  local dest=$work/$(relative_path "$n" "$package" "$config" "$side")
  mkdir -p "$dest"
  export CIRCUIT_FACTS=$dest
  echo "$dest"
  local opts=(--manifest-path "$manifest" --target "$target")
  local selected=$features
  if [[ $package = embassy-net-nrf91 && $side = base ]]; then selected=nrf-pac/nrf9160; fi
  if [[ $features == mcxa256 && $side == base ]]; then selected=mcxa2xx; fi
  if [[ $package == embassy-stm32-wpan && $side == base ]]; then
    cargo update --manifest-path "$manifest" -p stm32wb-hci-macros --precise 0.1.1
  fi
  if cargo fetch "${opts[@]}" --target "$host" >"$dest/fetch.log" 2>&1 &&
     sandbox-exec -p "$profile" cargo check --offline "${opts[@]}" --features "$selected" "$@" >"$dest/check.log" 2>&1 &&
     compgen -G "$dest/*.jsonl" >/dev/null; then
    touch "$dest/ok"
  else
    tail -6 "$dest"/*.log
    failed=1
  fi
 done
}
matrix(){
pair 7248 embassy-stm32 "$arm" stm32f407vg --lib
pair 7248 embassy-usb "$arm" block-device-driver --lib
pair 7248 embassy-mcxa thumbv8m.main-none-eabihf mcxa5xx --lib
pair 7248 embassy-nrf "$arm" nrf52840 --lib
pair 7248 embassy-rp thumbv6m-none-eabi rp2040 --lib
pair 7248 embassy-stm32-wpan "$arm" stm32wb55rg,wb-ble,wb-mac --lib
pair 7248 embassy-mspm0 thumbv6m-none-eabi mspm0g1505pt --lib
pair 7223 embassy-usb "$arm" block-device-driver --lib
for package in embassy-usb-synopsys-otg embassy-boot embassy-net-driver-channel cyw43 embassy-net-adin1110 embassy-executor embassy-embedded-hal embassy-time embassy-usb-logger embassy-sync embassy-usb-dfu embassy-net-enc28j60 embassy-net-ppp embassy-net-wiznet embassy-usb-driver; do
 pair 7248 "$package" "$arm" '' --lib
done
pair 1522 . "$host" '' --lib
pair 1528 . "$host" '' --lib
pair 8587 tokio x86_64-unknown-linux-gnu full --lib --test io_async_fd
RUSTFLAGS='--cfg tokio_unstable' pair 8566 tokio x86_64-unknown-linux-gnu full,io-uring --lib
pair 2824 ratatui-widgets "$host" '' --lib
pair 11315 arrow-buffer "$host" '' --lib
pair 11334 parquet "$host" '' --lib --bench push_decoder
pair 26085 datafusion/optimizer "$host" '' --lib
pair 26020 datafusion/proto "$host" '' --lib
for n in 29275 29146; do pair "$n" crates/ty_python_semantic "$host" '' --lib; done
for n in 17573 17544; do pair "$n" . "$host" '' --lib; done
pair 7248 embassy-net-esp-hosted "$arm" esp-hosted-fg --lib
pair 7248 embassy-net-esp-hosted "$arm" esp-hosted-mcu --lib
pair 7248 embassy-net-nrf91 "$arm" nrf-pac/nrf9160,tx-buf-count-4 --lib
pair 7248 embassy-net "$arm" dns,medium-ethernet,ipv4,tcp,udp --lib
pair 7248 embassy-stm32 thumbv8m.main-none-eabihf stm32l552ze,dual-bank,time,time-driver-any --lib
pair 7248 embassy-stm32 "$arm" stm32h743zi,time,time-driver-any --lib
pair 7248 embassy-rp thumbv8m.main-none-eabihf rp235xa,time-driver --lib
pair 7248 embassy-mcxa thumbv8m.main-none-eabihf mcxa256 --lib
pair 26085 datafusion/optimizer "$host" '' --tests
pair 11334 parquet "$host" '' --tests
pair 7248 embassy-stm32 thumbv8m.main-none-eabihf stm32u575zi --lib
pair 7248 embassy-stm32 thumbv8m.main-none-eabihf stm32h563zi --lib
pair 2824 ratatui-widgets "$host" unstable-rendered-line-info --lib
pair 1528 . "$host" experimental-multiprocess --lib
pair 26020 datafusion/proto "$host" json --lib
pair 26020 datafusion/core "$host" '' --lib
pair 7248 embassy-stm32-wpan thumbv8m.main-none-eabihf stm32wba65ri,wba-ble,ble-stack-full,linklayer-ble-full,wb-hci --lib
pair 7223 embassy-usb "$host" block-device-driver --tests
pair 1528 . "$host" experimental-multiprocess --tests -p redb@4.4.0
}
matrix
exit "$failed"
