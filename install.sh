#!/bin/sh
# FluidStore installer for Linux. For your user only, no sudo, safe to run again.
#
#   curl -fsSL https://raw.githubusercontent.com/Lin8x/FluidStore/main/install.sh | sh
#   sh install.sh --version 1.2.3      # a specific version
#   sh install.sh --uninstall          # remove the app (settings stay unless --purge)
#
# The download is checked against SHA256SUMS, and SHA256SUMS against the FluidStore release key,
# before anything is installed.
set -eu
REPO="Lin8x/FluidStore"
FINGERPRINT="DC660D8175B864574B3F02AC82E2946E6AC08EBF"   # filled in by scripts/make-signing-keys.sh
ID="io.github.lin8x.fluidstore"
version=""; uninstall=0; purge=0; skip=0
while [ $# -gt 0 ]; do
  case "$1" in
    --version) version="${2#v}"; shift 2 ;;
    --uninstall) uninstall=1; shift ;;
    --purge) uninstall=1; purge=1; shift ;;
    --insecure-skip-signature) skip=1; shift ;;
    -h|--help) sed -n '2,9p' "$0"; exit 0 ;;
    *) echo "Unknown option: $1" >&2; exit 2 ;;
  esac
done
say() { printf '\033[1m%s\033[0m\n' "$*"; }
die() { printf 'Error: %s\n' "$*" >&2; exit 1; }
[ "$(uname -s)" = Linux ] || die "This installer is for Linux. On Windows use install.ps1."
case "$(uname -m)" in x86_64|amd64) arch=x86_64 ;; aarch64|arm64) arch=aarch64 ;; *) die "Unsupported processor: $(uname -m)" ;; esac
data="${XDG_DATA_HOME:-$HOME/.local/share}"
dir="$HOME/Applications"; [ -d "$HOME/AppImages" ] && dir="$HOME/AppImages"
app="$dir/fluidstore.appimage"; entry="$data/applications/$ID.desktop"; icon="$data/icons/hicolor/scalable/apps/$ID.svg"

if [ "$uninstall" = 1 ]; then
  rm -f "$app" "$entry" "$icon"
  if [ "$purge" = 1 ]; then rm -rf "${data:?}/$ID"; say "FluidStore and its settings were removed."; else say "FluidStore was removed. Its settings are still in $data/$ID (use --purge to delete them)."; fi
  exit 0
fi
command -v curl >/dev/null 2>&1 || die "curl is required"
tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT INT TERM
[ -n "$version" ] || version="$(curl -fsSLI -o /dev/null -w '%{url_effective}' "https://github.com/$REPO/releases/latest" | sed -n 's|.*/releases/tag/v\{0,1\}||p')"
[ -n "$version" ] || die "Couldn't find the newest release"
file="FluidStore-linux-$arch.AppImage"; base="https://github.com/$REPO/releases/download/v$version"
say "Downloading FluidStore $version"
for f in "$file" SHA256SUMS SHA256SUMS.asc; do curl -fL --progress-bar --proto '=https' --tlsv1.2 -o "$tmp/$f" "$base/$f"; done

if [ "$skip" = 1 ]; then say "Warning: skipping the signature check."
else
  command -v gpg >/dev/null 2>&1 || die "gpg is needed to check the download (install gnupg, or pass --insecure-skip-signature)"
  GNUPGHOME="$tmp/gnupg"; export GNUPGHOME; mkdir -m 700 "$GNUPGHOME"
  curl -fsSL "https://raw.githubusercontent.com/$REPO/main/docs/release-key.asc" -o "$tmp/key.asc"
  gpg --batch --quiet --import "$tmp/key.asc" 2>/dev/null
  # Only this exact key counts, whatever file was downloaded.
  gpg --batch --status-fd 1 --verify "$tmp/SHA256SUMS.asc" "$tmp/SHA256SUMS" 2>/dev/null | grep "VALIDSIG $FINGERPRINT" >/dev/null || die "SHA256SUMS is not signed by the FluidStore release key. Nothing was installed."
  say "Signature OK."
fi
want="$(grep " \*\{0,1\}$file\$" "$tmp/SHA256SUMS" | cut -d' ' -f1)"
[ -n "$want" ] && [ "$want" = "$(sha256sum "$tmp/$file" | cut -d' ' -f1)" ] || die "The download doesn't match the signed list. Nothing was installed."
say "Checksum OK."

mkdir -p "$dir" "$(dirname "$entry")" "$(dirname "$icon")"
chmod 755 "$tmp/$file"; mv "$tmp/$file" "$app.new"; mv "$app.new" "$app"
curl -fsSL "https://raw.githubusercontent.com/$REPO/v$version/apps/desktop/src-tauri/icons/linux/hicolor/scalable/apps/$ID.svg" -o "$icon" || true
cat > "$entry" <<EOF
[Desktop Entry]
Type=Application
Name=FluidStore
GenericName=App store
Comment=Find, install and update apps from every source
Exec="$app"
Icon=$ID
Terminal=false
Categories=System;PackageManager;
StartupWMClass=fluidstore
EOF
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$data/applications" 2>/dev/null || true
say "FluidStore $version is ready. Find it in your app menu, or run $app"
say "It updates itself: Settings, About and updates."
