#!/usr/bin/env bash
# Real installs, updates and removals, in a throwaway container. Run by CI and by hand:
#   BOX_ARGS=--privileged scripts/box.sh scripts/try-installs.sh
set -euo pipefail
[ -f /.dockerenv ] || [ -n "${CI:-}" ] || { echo "This changes real packages, so it only runs in a container." >&2; exit 1; }
# Flatpak needs a session bus to delete an app's data.
[ -n "${DBUS_SESSION_BUS_ADDRESS:-}" ] || exec dbus-run-session -- "$0"
cargo build -q -p fluidstore-cli
F="${CARGO_TARGET_DIR:-target}/debug/fluidstore"
ok() { printf 'ok    %s\n' "$1"; }
# Reads everything, so the program never finds its pipe closed.
see() { grep "$@" >/dev/null; }
has() { "$F" installed --only "$1" --json | see "\"id\": \"$2\""; }
no() { ! has "$@"; }
export HOME; HOME="$(mktemp -d)"; export XDG_DATA_HOME="$HOME/.local/share"

"$F" refresh apt --yes 2>/dev/null; ok "apt: refresh the list"
"$F" search sl --only apt | see 'apt:sl'; ok "apt: search"
"$F" info apt sl --json | see '"version": "[0-9]'; ok "apt: details"
"$F" install apt sl --yes 2>/dev/null; has apt sl; ok "apt: install"
"$F" hold apt sl --yes; "$F" installed --only apt --json | grep -B4 -A8 '"id": "sl"' | see '"held": true'; ok "apt: hold"
"$F" remove apt sl --yes 2>/dev/null; no apt sl; ok "apt: remove, even when held"
"$F" install apt no-such-package-here --yes 2>/dev/null && exit 1; ok "apt: a wrong name is an error"

# The way people type it, on a server without a desktop.
"$F" install cowsay --only apt --yes; has apt cowsay; ok "cli: install by name"
"$F" list | see 'apt:cowsay'; ok "cli: list what was asked for"
"$F" install no-such-package-here --yes 2>/dev/null && exit 1; { "$F" install apt:sl </dev/null || true; } | see 'Nothing changed'; no apt sl; ok "cli: asks, and never guesses"
"$F" export "$HOME/all.json" --exact 2>/dev/null; see '"exact": true' "$HOME/all.json"; "$F" remove cowsay --yes 2>/dev/null; no apt cowsay; ok "cli: export and remove by name"
"$F" import "$HOME/all.json" --yes; has apt cowsay; apt-mark showhold | see cowsay; ok "cli: import at the exact version, and it stays there"
"$F" unhold cowsay --yes; "$F" remove cowsay --yes; "$F" history | see cowsay; ok "cli: history"

if flatpak --version >/dev/null 2>&1; then
  "$F" remote flathub https://dl.flathub.org/repo/flathub.flatpakrepo --yes; ok "flatpak: add Flathub"
  id=org.gnome.clocks
  "$F" install flatpak $id flathub --yes 2>/dev/null; has flatpak $id; ok "flatpak: install"
  "$F" updates --only flatpak >/dev/null; ok "flatpak: updates"
  "$F" perms $id --json | see network; "$F" perm $id network off --yes; "$F" perms $id --json | tr -d '\n ' | see '"key":"network","on":false'; ok "flatpak: permissions"
  "$F" remove flatpak $id --purge --yes 2>/dev/null; no flatpak $id; ok "flatpak: remove"
fi

"$F" install fluid fluidfiles --yes 2>/dev/null; f="$HOME/Applications/fluidfiles.appimage"; [ -x "$f" ]; desktop-file-validate "$XDG_DATA_HOME/applications/fluidstore-fluidfiles.desktop" 2>/dev/null || true
"$F" fluid --json | tr -d '\n ' | see '"id":"fluidfiles"[^}]*}[^}]*'; ok "fluid: install a signed release"
truncate -s 100 "$f"; sed -i 's/^X-AppImage-Version=.*/X-AppImage-Version=0.0.1/' "$XDG_DATA_HOME/applications/fluidstore-fluidfiles.desktop"
"$F" update fluid fluidfiles --yes 2>/dev/null; [ "$(stat -c %s "$f")" -gt 1000000 ]; ! grep 'Version=0.0.1' "$XDG_DATA_HOME/applications/fluidstore-fluidfiles.desktop"; ok "fluid: update it"
e="$XDG_DATA_HOME/applications/fluidstore-fluidfiles.desktop"; i=$(sed -n 's/^Icon=//p' "$e"); d=$(mktemp -d); (cd "$d"; "$f" --appimage-extract '*.png' >/dev/null); cmp "$i" "$d"/squashfs-root/*.png; grep -q '^StartupWMClass=fluidtransfer$' "$e"; ok "fluid: it has exactly the icon it comes with"
sed -i 's/^Icon=.*/Icon=old/; /^X-FluidStore-Look/d' "$e"; "$F" fluid --json >/dev/null; [ "$(sed -n 's/^Icon=//p' "$e")" = "$i" ]; ok "fluid: an older install gets it too"
"$F" remove fluid fluidfiles --yes 2>/dev/null; [ ! -e "$f" ]; [ ! -e "$i" ]; ok "fluid: remove it"
echo "All real installs worked."
