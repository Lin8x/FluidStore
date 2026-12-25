#!/usr/bin/env bash
# Export the app icon in every size and format from web/app/icons.js. Needs Chrome.
source "$(dirname "$0")/lib.sh"
need_web
node scripts/icons.mjs
