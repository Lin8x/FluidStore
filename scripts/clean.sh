#!/usr/bin/env bash
# Remove build output. --all also removes installed dependencies.
source "$(dirname "$0")/lib.sh"
rm -rf dist
cargo clean
[ "${1:-}" = --all ] && rm -rf web/node_modules apps/desktop/src-tauri/gen
say "Clean"
