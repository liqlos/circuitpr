#!/bin/bash
set -e
cd "$1"
shift
for id in "$@"; do
 args=()
 test_args=(--lib)
 case "$id" in
  603) args=(--no-default-features --features sirocco);;
  1158) test_args=(--test test_std);;
  1384) args=(--features raw_value); test_args=(--test test);;
  2098) args=(--all-features); test_args=(--test test_path);;
  3177) args=(--no-default-features);;
  3626) args=(-p grep-printer);;
  1274) args=(-p toml_edit);;
  4214) args=(--no-default-features --features regex-onig);;
 esac
 docker run --rm --network none --cap-drop=ALL --security-opt=no-new-privileges \
   -v "$PWD/../transfer/$id:/head:ro" -v "$PWD/cache:/cache" -v "$PWD/$id:/trial" \
   -e CARGO_HOME=/cache -e CARGO_TARGET_DIR=/trial/target -e CARGO_INCREMENTAL=0 -e CARGO_PROFILE_TEST_DEBUG=0 \
   circuitpr-local-replay bash -ec '
     cp -r /head/. /tmp/src
     cd /tmp/src
     cp -R /trial/files/. .
     test_args=()
     while [[ "$1" != -- ]]; do test_args+=("$1"); shift; done
     shift
     RUSTC_BOOTSTRAP=1 cargo rustc --lib --offline "$@" -- -Zmir-opt-level=0 -Zmir-include-spans=yes --emit=mir=/trial/code.mir > /trial/mir.log 2>&1
     for log in run repeat; do
       cargo test --offline "${test_args[@]}" ${@+"$@"} -- --show-output --format pretty --test-threads=1 > "/trial/$log.log" 2>&1
     done
   ' _ "${test_args[@]}" -- "${args[@]}" > "$id/build.log" 2>&1 || {
      echo "$id failed"
      tail -15 "$id/mir.log" "$id/run.log" "$id/build.log" 2>/dev/null || true
      exit 1
   }
 echo "$id complete"
done
