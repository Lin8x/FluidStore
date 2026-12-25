# shellcheck shell=bash
# Shared helpers for scripts/*.sh
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT" || exit 1
say() { printf '\033[1m==> %s\033[0m\n' "$*"; }
warn() { printf '\033[33mwarning:\033[0m %s\n' "$*" >&2; }
die() { printf '\033[31merror:\033[0m %s\n' "$*" >&2; exit 1; }
have() { command -v "$1" >/dev/null 2>&1; }
for d in "$HOME/.cargo/bin" "${PNPM_HOME:-$HOME/.local/share/pnpm}" "$HOME/.local/bin"; do
  case ":$PATH:" in *":$d:"*) ;; *) [ -d "$d" ] && PATH="$d:$PATH" ;; esac
done
export PATH
export VERSION
VERSION="$(sed -n '/^\[workspace.package\]/,/^\[/ s/^version *= *"\(.*\)"/\1/p' Cargo.toml)"
need() { for t in "$@"; do have "$t" || die "$t is not installed. Run scripts/doctor.sh to see what is missing."; done; }
need_web() { need node pnpm cargo; [ -d "$ROOT/web/node_modules" ] || die "The build tools are not installed. Run: pnpm --dir web install"; }
# Tauri's command, run where it finds src-tauri/tauri.conf.json.
tauri() { need_web; (cd "$ROOT/apps/desktop" && "$ROOT/web/node_modules/.bin/tauri" "$@"); }
