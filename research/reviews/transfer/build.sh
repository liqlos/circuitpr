#!/bin/bash
set -e
cd "$1"
shift
tool=$(docker run --rm circuitpr-local-replay rustup show active-toolchain | cut -d' ' -f1)
export image=circuitpr-local-replay
for id in "$@"; do
 mkdir -p "$id-out" cache
 args=()
 case "$id" in
 603) args=(--no-default-features --features sirocco);;
 1384) args=(--features raw_value);;
 2098) args=(--features full);;
 3177) args=(--no-default-features);;
 3626) args=(-p grep-printer);;
 1274) args=(-p toml_edit);;
 4214) args=(--no-default-features --features regex-onig);;
 esac
 common=(docker run --rm --cap-drop=ALL --security-opt=no-new-privileges -v "$PWD/$id:/head:ro" -v "$PWD/cache:/cache" -e CARGO_HOME=/cache -e RUSTUP_TOOLCHAIN="$tool")
 "${common[@]}" "$image" bash -ec 'cp -r /head/. /tmp/src; cd /tmp/src; cargo fetch --target "$(rustc --print host-tuple)"' > "$id.fetch" 2>&1 || { tail -6 "$id.fetch"; exit 1; }
 "${common[@]}" --network none -v "$PWD/$id-out:/trial" -e CARGO_PROFILE_TEST_DEBUG=0 -e CARGO_INCREMENTAL=0 -e CARGO_TARGET_DIR=/trial/target "$image" bash -ec 'cp -r /head/. /tmp/src; cd /tmp/src; RUSTC_BOOTSTRAP=1 cargo rustc --lib --offline "$@" -- -Zmir-opt-level=0 -Zmir-include-spans=yes --emit=mir=/trial/code.mir; RUSTC_BOOTSTRAP=1 cargo rustc --lib --offline "$@" -- -Zunpretty=thir-flat > /tmp/t; cp /tmp/t /trial/thir; case "${1:-}" in
  --features) case "$2" in
    full) cargo test --offline --all-features --test test_path;;
    raw_value) cargo test --offline "$@" --test test;;
    *) cargo test --offline --lib "$@";;
  esac;;
  *) cargo test --offline --lib "$@";;
 esac' _ "${args[@]}" > "$id.run" 2>&1 || { tail -5 "$id.run"; exit 1; }
 if [[ "$id" == 1158 ]]; then
   "${common[@]}" --network none -v "$PWD/$id-out:/trial" -e CARGO_PROFILE_TEST_DEBUG=0 -e CARGO_INCREMENTAL=0 -e CARGO_TARGET_DIR=/trial/target "$image" \
     bash -ec 'cp -r /head/. /tmp/src; cd /tmp/src; cargo test --offline --test test_std' > "$id.test" 2>&1
 fi
 echo "$id"
done
