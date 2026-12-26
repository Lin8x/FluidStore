#!/usr/bin/env bash
# Real Android apps through real Waydroid, on GitHub's machine. Not for your own computer.
set -euo pipefail
[ -n "${CI:-}" ] || { echo "This sets up a whole Android, so it only runs in CI." >&2; exit 1; }
out="$PWD/android-test"; mkdir -p "$out"
ok() { printf 'ok    %s\n' "$1"; }
shot() { import -window root "$out/$1.png" 2>/dev/null || true; }
trap 'set +e; shot end; sudo timeout 15 lxc-start -P /var/lib/waydroid/lxc -n waydroid -F -l DEBUG -o "$out/lxc.log" > "$out/lxc.out" 2>&1; sudo dmesg | tail -40 > "$out/dmesg.txt"; waydroid status || true; sudo cp /var/lib/waydroid/waydroid.log "$out/" 2>/dev/null; waydroid --details-to-stdout app remove org.billthefarmer.editor > "$out/remove.txt" 2>&1; sleep 8; waydroid app list > "$out/list.txt" 2>&1; sudo waydroid shell -- pm uninstall org.billthefarmer.editor > "$out/pm.txt" 2>&1; sudo waydroid shell -- pm list packages -3 >> "$out/pm.txt" 2>&1; sudo timeout 20 waydroid shell -- logcat -d > "$out/logcat.txt" 2>&1; sudo chmod -R a+r "$out"' EXIT

sudo apt-get update -q; sudo apt-get install -yq xvfb imagemagick dbus-x11 openbox pipewire-pulse xdotool desktop-file-utils
sudo modprobe binder_linux
sudo scripts/setup-waydroid.sh; ok "set up Waydroid"
# This machine has no graphics card, so Android draws with the processor.
sudo sed -i '/^\[properties\]/a ro.hardware.gralloc = default\nro.hardware.egl = swiftshader' /var/lib/waydroid/waydroid.cfg; sudo cat /var/lib/waydroid/waydroid.cfg
sudo waydroid upgrade -o || true
sudo systemctl restart waydroid-container; sleep 3

cargo build -q -p fluidstore-cli; F="$PWD/target/debug/fluidstore"
export FLUIDSTORE_DATA="$PWD/target/android-data"
Xvfb :9 -screen 0 1280x860x24 >/dev/null 2>&1 & export DISPLAY=:9; sleep 2
unset WAYLAND_DISPLAY; export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"; [ -d "$XDG_RUNTIME_DIR" ] || { sudo mkdir -p "$XDG_RUNTIME_DIR"; sudo chown "$(id -u)" "$XDG_RUNTIME_DIR"; chmod 700 "$XDG_RUNTIME_DIR"; }
if [ -z "${DBUS_SESSION_BUS_ADDRESS:-}" ]; then eval "$(dbus-launch --sh-syntax)"; export DBUS_SESSION_BUS_ADDRESS; fi
openbox >/dev/null 2>&1 & sleep 1
# Every desktop has a sound server; this bare machine needs one started. Android won't start without it.
pipewire >/dev/null 2>&1 & pipewire-pulse >/dev/null 2>&1 & sleep 3; ls -la "$XDG_RUNTIME_DIR/pulse"

id=org.billthefarmer.editor
"$F" refresh fdroid --yes; "$F" search "text editor" --only fdroid --json > "$out/search.json"; grep "$id" "$out/search.json" >/dev/null; ok "read the real catalogs"
"$F" install fdroid $id --yes; "$F" installed --only fdroid --json > "$out/installed.json"; grep "$id" "$out/installed.json" >/dev/null; ok "install an Android app"
shot installed
"$F" open fdroid $id; sleep 25; shot open; ok "open it"
"$F" remove fdroid $id --yes; "$F" installed --only fdroid --json > "$out/after.json"; if grep "$id" "$out/after.json" >/dev/null; then exit 1; fi; ok "remove it"
# An older version, put in by hand: FluidStore should offer the update and Android should really take it.
number() { sudo waydroid shell -- dumpsys package $id | sed -n 's/.*versionCode=\([0-9]*\).*/\1/p' | head -1; }
old=$(curl -fsSL "https://f-droid.org/api/v1/packages/$id" | grep -o '"versionCode": *[0-9]*' | grep -o '[0-9]*' | sort -n | head -1); curl -fsSL "https://f-droid.org/repo/${id}_$old.apk" -o /tmp/old.apk
waydroid app install /tmp/old.apk; sleep 20; echo "older: $(number), wanted $old"; [ "$(number)" = "$old" ]
echo "{\"links\":[{\"android\":\"$id\",\"version\":\"old\",\"number\":$old}]}" > "$FLUIDSTORE_DATA/store.json"
"$F" updates --only fdroid --json | grep "$id" >/dev/null; "$F" update fdroid $id --yes; echo "now: $(number)"; [ "$(number)" -gt "$old" ]; ok "update it, and Android agrees"
# Closing the window by hand must not leave it stuck.
pkill weston; sleep 2; "$F" open fdroid $id; sleep 20; shot again; ok "open it again after its window was closed"
waydroid session stop; pkill weston; ok "close Android"
echo "Android apps work."
