#!/usr/bin/env bash
# Checks formatting and common mistakes, and that no private key slipped in.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo fmt --check
cargo clippy --all-targets -- -D warnings
for f in mockups/*/*.js web/app/*.js web/tests/*.js; do node --check "$f"; done
if git ls-files -z | xargs -0 grep -lE -e '-----BEGIN [A-Z ]*PRIVATE KEY' 2>/dev/null; then echo "A private key is in the files above." >&2; exit 1; fi
echo "Lint passed."
