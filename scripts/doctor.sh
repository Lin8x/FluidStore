#!/usr/bin/env bash
# Checks the tools each part of the project needs and says how to fix what's missing.
source "$(dirname "$0")/lib.sh"
ok=0; bad=0
check() { # label, command, fix
  if eval "$2" >/dev/null 2>&1; then printf '  \033[32mok\033[0m   %s\n' "$1"; ok=$((ok+1)); else printf '  \033[31mmiss\033[0m %s  ->  %s\n' "$1" "$3"; bad=$((bad+1)); fi
}
echo "FluidStore $VERSION"
echo "Engine"
check "cargo" "cargo --version" "https://rustup.rs"
check "rustfmt / clippy" "cargo fmt --version && cargo clippy --version" "rustup component add rustfmt clippy"
check "node 22+" "node -e 'process.exit(+process.versions.node.split(\".\")[0] >= 22 ? 0 : 1)'" "https://nodejs.org"
check "web/node_modules" "test -d web/node_modules" "pnpm --dir web install"
echo "Desktop"
case "$(uname -s)" in
  Linux) check "webkit2gtk-4.1" "pkg-config --exists webkit2gtk-4.1" "sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev patchelf" ;;
  Darwin) check "Xcode command line tools" "xcode-select -p" "xcode-select --install" ;;
esac
echo "Release tools (optional)"
check "git-cliff" "git-cliff --version" "cargo install git-cliff"
check "gpg" "gpg --version" "install GnuPG"
check "docker" "docker version" "https://docs.docker.com/get-docker/"
check "gh" "gh --version" "https://cli.github.com"
echo
echo "$ok ok, $bad missing"
