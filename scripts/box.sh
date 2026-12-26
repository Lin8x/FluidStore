#!/usr/bin/env bash
# Run a command in a throwaway container with this folder in it: scripts/box.sh cargo build
# Real installs and updates are tried in there, never on the computer itself.
source "$(dirname "$0")/lib.sh"
need docker
mkdir -p "$HOME/.cargo/bin" "$HOME/.rustup"
docker image inspect fluidstore-box >/dev/null 2>&1 || docker build -t fluidstore-box packaging/linux
mkdir -p "$HOME/.cache/fluidstore-box/cargo"
exec docker run --rm -i ${BOX_ARGS:-} -v "$ROOT:/src" -v "$HOME/.rustup:/root/.rustup:ro" -v "$HOME/.cargo/bin:/root/.cargo/bin:ro" \
  -v "$HOME/.cache/fluidstore-box/cargo:/cargo" -e CARGO_HOME=/cargo -e CARGO_TARGET_DIR=/cargo/target -e RUSTUP_HOME=/root/.rustup -e FLUIDSTORE_GITHUB_TOKEN \
  -e PATH=/root/.cargo/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin -w /src fluidstore-box "$@"
