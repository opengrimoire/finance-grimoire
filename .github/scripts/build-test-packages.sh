#!/usr/bin/env bash
# Builds the packages of this system for a test, with a small data set that they trust.
# Usage: build-test-packages.sh <target folder> <kinds of packages, with commas>
#
# The target gets `site` with the signed data, and `packages`. The keys of the data exist only while they sign.
set -euo pipefail

target=$1
kinds=$2
fixtures=apps/client/fixtures
bundles=${CARGO_TARGET_DIR:-target}/debug/bundle

mkdir -p "$target/packages"
# A package of an earlier build, from the cache, never counts.
rm -rf "$bundles"
cargo run --locked --package fg-publish --example fixture_site -- \
  "$target/site" "$fixtures/companies/aapl" "$fixtures/companies/ba" "$fixtures/histories/nflx"
FG_TRUSTED_ROOT=$target/site/root.json pnpm --dir apps/client tauri build --debug \
  --config src-tauri/tauri.test.conf.json --bundles "$kinds" -- --locked
find "$bundles" -maxdepth 2 -type f \( -name "*.AppImage" -o -name "*.deb" -o -name "*.exe" \) \
  -exec cp {} "$target/packages/" \;
ls -l "$target/packages"
