#!/usr/bin/env bash
# Swaps Waydroid's Android for the one that has Google Play. Needs administrator rights:
#   pkexec scripts/setup-waydroid-play.sh            swap it
#   pkexec scripts/setup-waydroid-play.sh --number   print the number Google asks for
#
# Apps and data of the Android in use now are kept in ~/.local/share/waydroid/data-before-play.
# Go back with: sudo waydroid init -f -s VANILLA, then move that folder back to "data".
set -euo pipefail
export PATH=/usr/sbin:/usr/bin:/sbin:/bin
[ "$(id -u)" = 0 ] || { echo "Run this as administrator, for example with pkexec." >&2; exit 1; }
command -v waydroid >/dev/null || { echo "Waydroid isn't installed yet." >&2; exit 1; }

if [ "${1:-}" = --number ]; then
  db=/data/data/com.google.android.gsf/databases/gservices.db
  n="$(waydroid shell sqlite3 "$db" "select value from main where name = 'android_id';" 2>/dev/null | tr -dc 0-9 || true)"
  echo "number=$n"
  exit 0
fi

user="${PKEXEC_UID:-${SUDO_UID:-}}"
[ -n "$user" ] || { echo "Start this with pkexec or sudo, so it knows whose Android it is." >&2; exit 1; }
home="$(getent passwd "$user" | cut -d: -f6)"
data="$home/.local/share/waydroid/data"

echo "Closing Android"
systemctl stop waydroid-container 2>/dev/null || true
echo "Getting Android with Google Play, about 1.2 GB"
if ! waydroid init -f -s GAPPS; then
  systemctl start waydroid-container || true
  echo "The download didn't work, so try again. Your Android apps weren't touched." >&2
  exit 1
fi
# Google Play doesn't start on data from an Android without it, so this one begins fresh.
if [ -d "$data" ]; then
  keep="$home/.local/share/waydroid/data-before-play"
  [ ! -e "$keep" ] || keep="$keep-$(date +%Y%m%d-%H%M%S)"
  mv -- "$data" "$keep"
  echo "Your Android apps and data so far are in $keep"
fi
systemctl start waydroid-container
echo "Android with Google Play is ready."
