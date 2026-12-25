#!/usr/bin/env bash
# Runs every test. They use recorded, made-up answers, so nothing on this computer changes.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo test
