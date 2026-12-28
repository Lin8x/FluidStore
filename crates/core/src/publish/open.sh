#!/usr/bin/env bash
# Made by FluidStore. Opens an app on a screen nobody sees. It should still run after 20 seconds, or end well.
set -uo pipefail
command -v xvfb-run > /dev/null || { sudo apt-get update -qq && sudo apt-get install -y -qq xvfb > /dev/null; }
code=0
timeout -k 5 20 xvfb-run -a "$@" || code=$?
case "$code" in
  0 | 124 | 137) echo "It opens." ;;
  *) echo "::error::It installs, but it doesn't open (code $code). The lines above say why"; exit 1 ;;
esac
