#!/bin/bash
set -eu
mkdir -p "$1/check"
docker run --rm --network none --cap-drop=ALL --security-opt=no-new-privileges \
 -v "$PWD/observations/dispatch.rs:/tmp/dispatch.rs:ro" -v "$1/check:/trial" -w /tmp \
 circuitpr-local-replay bash -ec '
    export RUSTC_BOOTSTRAP=1
    rustc --crate-type lib -Zmir-opt-level=0 -Zmir-include-spans=yes --emit=mir=/trial/code.mir,llvm-ir=/trial/bound.ll -Ccodegen-units=1 -Cdebuginfo=2 -Cno-prepopulate-passes dispatch.rs
    rustc --crate-type lib -Zunpretty=thir-flat dispatch.rs > /trial/linked.thir'
