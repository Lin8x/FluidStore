#!/bin/sh
# Print the "Which file?" part of the release notes. GitHub lists files by name, which puts the
# ARM ones first, and they can't start on an ordinary PC.
#   scripts/release-downloads.sh v1.2.3
set -eu
u="https://github.com/Lin8x/FluidStore/releases/download/$1/FluidStore"
c="https://github.com/Lin8x/FluidStore/releases/download/$1/fluidstore-cli"
cat <<EOF

### Which file?

| Your device | Download |
|---|---|
| **Linux, most PCs** (Intel or AMD) | [AppImage]($u-linux-x86_64.AppImage) · [.deb]($u-linux-amd64.deb) · [.rpm]($u-linux-x86_64.rpm) |
| **Linux on ARM** (Raspberry Pi and similar) | [AppImage]($u-linux-aarch64.AppImage) · [.deb]($u-linux-arm64.deb) · [.rpm]($u-linux-aarch64.rpm) |
| **Windows** | [Installer]($u-windows-x64-setup.exe) · [MSI]($u-windows-x64.msi) · [Portable]($u-windows-x64-portable.zip) |
| **Android** phone, tablet or TV | [APK]($u.apk) |
| **Server or terminal,** no desktop needed | [Linux]($c-linux-x86_64) · [Linux ARM]($c-linux-aarch64) · [Windows]($c-windows-x64.exe) |

Files named \`aarch64\` or \`arm64\` don't start on Intel and AMD computers.
EOF
