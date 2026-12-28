#!/bin/sh
# FluidStore for the command line and servers. Needs no desktop. Safe to run again.
#
#   curl -fsSL https://raw.githubusercontent.com/Lin8x/FluidStore/main/install-cli.sh | sh
#   sh install-cli.sh --version 1.2.3      # a specific version
#   sh install-cli.sh --uninstall          # remove it (settings stay)
#
# As root it goes to /usr/local/bin, otherwise to ~/.local/bin. The download is checked against
# SHA256SUMS, and SHA256SUMS against the FluidStore release key, before anything is installed.
set -eu
REPO="Lin8x/FluidStore"
FINGERPRINT="DC660D8175B864574B3F02AC82E2946E6AC08EBF"   # filled in by scripts/make-signing-keys.sh
version=""; uninstall=0; skip=0
while [ $# -gt 0 ]; do
  case "$1" in
    --version) version="${2#v}"; shift 2 ;;
    --uninstall) uninstall=1; shift ;;
    --insecure-skip-signature) skip=1; shift ;;
    -h|--help) sed -n '2,10p' "$0"; exit 0 ;;
    *) echo "Unknown option: $1" >&2; exit 2 ;;
  esac
done
say() { printf '\033[1m%s\033[0m\n' "$*"; }
die() { printf 'Error: %s\n' "$*" >&2; exit 1; }
[ "$(uname -s)" = Linux ] || die "This installer is for Linux. On Windows, download fluidstore-cli-windows-x64.exe."
case "$(uname -m)" in x86_64|amd64) arch=x86_64 ;; aarch64|arm64) arch=aarch64 ;; *) die "Unsupported processor: $(uname -m)" ;; esac
if [ "$(id -u)" = 0 ]; then dir=/usr/local/bin; else dir="$HOME/.local/bin"; fi
app="$dir/fluidstore"
if [ "$uninstall" = 1 ]; then
  if [ -x "$app" ]; then "$app" auto off >/dev/null 2>&1 || true; rm -f "$app"; say "FluidStore was removed from $dir."; else say "There is no FluidStore in $dir."; fi
  exit 0
fi
command -v curl >/dev/null 2>&1 || die "curl is required"
tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT INT TERM
[ -n "$version" ] || version="$(curl -fsSLI -o /dev/null -w '%{url_effective}' "https://github.com/$REPO/releases/latest" | sed -n 's|.*/releases/tag/v\{0,1\}||p')"
[ -n "$version" ] || die "Couldn't find the newest release"
file="fluidstore-cli-linux-$arch"; base="https://github.com/$REPO/releases/download/v$version"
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

mkdir -p "$dir"
chmod 755 "$tmp/$file"; mv "$tmp/$file" "$app.new"; mv "$app.new" "$app"
say "FluidStore $version is ready: $app"
case ":$PATH:" in *":$dir:"*) say "Start with: fluidstore help" ;; *) say "Add $dir to your PATH, or start it with: $app help" ;; esac
