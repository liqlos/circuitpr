#!/bin/bash
set -eu
mkdir -p "$1"
docker run --rm --network none --cap-drop=ALL --security-opt=no-new-privileges -v "$PWD/controls.rs:/tmp/controls.rs:ro" -v "$1:/trial" -w /tmp circuitpr-local-replay bash -ec '
export RUSTC_BOOTSTRAP=1
rustc -Zmir-opt-level=0 -Zmir-include-spans=yes --emit=mir=/trial/code.mir,link=/tmp/check controls.rs
rustc -Zunpretty=thir-flat controls.rs > /trial/thir
/tmp/check > /trial/observed'
