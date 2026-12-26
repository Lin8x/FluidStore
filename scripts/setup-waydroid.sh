#!/usr/bin/env bash
# Installs Waydroid (Android apps on Linux) on Debian and Ubuntu. Needs administrator rights:
#   pkexec /path/to/FluidStore/scripts/setup-waydroid.sh
#
# What it changes:
#   * adds Waydroid's own package source, limited to its own signing key
#   * installs waydroid, and weston (a small window that lets it run on an X11 desktop)
#   * downloads its Android system (about 1 GB) into /var/lib/waydroid, without Google apps
# Undo it all with: scripts/setup-waydroid.sh --remove
set -euo pipefail
export PATH=/usr/sbin:/usr/bin:/sbin:/bin DEBIAN_FRONTEND=noninteractive
[ "$(id -u)" = 0 ] || { echo "Run this as administrator, for example with pkexec." >&2; exit 1; }
KEY=7CE0331F71E0A238BB1002D70E406D181DCEE19C
ring=/usr/share/keyrings/waydroid.gpg list=/etc/apt/sources.list.d/waydroid.list

if [ "${1:-}" = --remove ]; then
  waydroid session stop 2>/dev/null || true
  systemctl stop waydroid-container 2>/dev/null || true
  apt-get purge -y waydroid
  rm -rf /var/lib/waydroid "$ring" "$list"
  echo "Waydroid is gone. weston stays; remove it with: apt-get remove weston"
  exit 0
fi

. /etc/os-release
code="${UBUNTU_CODENAME:-${VERSION_CODENAME:-}}"
tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT
curl -fsSL --proto '=https' --tlsv1.2 https://repo.waydro.id/waydroid.gpg -o "$tmp/key.gpg"
# Only the key that was checked by hand on 2026-12-26 is accepted.
got="$(gpg --homedir "$tmp" --batch --with-colons --show-keys "$tmp/key.gpg" 2>/dev/null | awk -F: '/^fpr:/ {print $10; exit}')"
[ "$got" = "$KEY" ] || { echo "Waydroid's signing key has changed, so nothing was installed." >&2; exit 1; }
curl -fsSLI --proto '=https' "https://repo.waydro.id/dists/$code/InRelease" >/dev/null || { echo "Waydroid has no packages for $code." >&2; exit 1; }
install -m 644 "$tmp/key.gpg" "$ring"
echo "deb [signed-by=$ring] https://repo.waydro.id/ $code main" > "$list"
# Look only at the new source, and never remove anything to make room for it.
apt-get update -o Dir::Etc::sourcelist="$list" -o Dir::Etc::sourceparts=- -o APT::Get::List-Cleanup=0
apt-get install -y --no-remove waydroid weston
modprobe binder_linux || true
[ -f /var/lib/waydroid/images/system.img ] || waydroid init -s VANILLA
systemctl start waydroid-container
echo "Waydroid is ready."
