#!/usr/bin/env bash
# Runs every test: the engine, then the real screens in Chrome. Nothing on this computer changes.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo test
[ -d web/node_modules ] || { echo "Run: pnpm --dir web install" >&2; exit 1; }
node web/tests/e2e.mjs
