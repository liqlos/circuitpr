#!/bin/bash
set -e
cd "$1"
for pair in "${@:2}"; do
 id="${pair%%:*}"
 target="${pair#*:}"
 docker run --rm --network none --cap-drop=ALL --security-opt=no-new-privileges \
   -v "$PWD/../transfer/$id:/head:ro" -v "$PWD/cache:/cache" -v "$PWD/$id:/trial" \
   -e CARGO_HOME=/cache -e CARGO_TARGET_DIR=/trial/target -e CARGO_INCREMENTAL=0 -e CARGO_PROFILE_TEST_DEBUG=0 \
   circuitpr-local-replay bash -ec '
     cp -r /head/. /tmp/src
     cd /tmp/src
     cp -R /trial/files/. .
     args=()
     if [[ "$1" == testsuite ]]; then args=(-p toml_edit); fi
     for log in "extra-$1" "repeat-extra-$1"; do
       cargo test --offline "${args[@]}" --test "$1" -- --show-output --format pretty --test-threads=1 > "/trial/$log.log" 2>&1
     done
   ' _ "$target" || { echo "$pair failed"; tail -12 "$id/extra-$target.log"; exit 1; }
 echo "$pair complete"
done
