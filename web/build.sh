#!/bin/sh
# Builds the browser page into web/page: kento's module and its bindings in pkg/, the example pictures in
# examples/, copied from the test fixtures, with the Great Wave's settings from web/examples/ and the discs' from
# their fixture, and the line naming the build in version.txt, PAGE_VERSION if it is set. Needs the
# wasm32-unknown-unknown target and wasm-bindgen-cli at the version web/Cargo.lock pins. Serve web/page as it is,
# for example with `python3 -m http.server -d web/page 8040`.
set -eu
cd "$(dirname "$0")/.."
cargo build --locked --release --manifest-path web/Cargo.toml --target wasm32-unknown-unknown --target-dir target
wasm-bindgen --target web --no-typescript --out-dir web/page/pkg target/wasm32-unknown-unknown/release/kento_web.wasm
mkdir -p web/page/examples
cp tests/fixtures/great-wave.jpg web/page/examples/great-wave.jpg
cp web/examples/great-wave.json web/page/examples/great-wave.json
cp tests/fixtures/discs.png web/page/examples/discs.png
cp tests/fixtures/curves/png-discs/settings.json web/page/examples/discs.json
version=$(awk '/^name = "kento"$/ { getline; gsub(/"/, "", $3); print $3 }' Cargo.lock)
printf '%s\n' "${PAGE_VERSION:-kento $version, built locally}" > web/page/version.txt
