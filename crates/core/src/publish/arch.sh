#!/usr/bin/env bash
# Made by FluidStore. Runs inside an empty Arch Linux: makes the package, installs it and opens it.
set -euo pipefail
pacman -Syu --noconfirm --needed base-devel xorg-server-xvfb xorg-xauth > /dev/null
useradd -m maker
echo 'maker ALL=(ALL) NOPASSWD: ALL' > /etc/sudoers.d/maker
cp -r /fs/out/aur /home/maker/pkg
chown -R maker /home/maker/pkg
cd /home/maker/pkg
# The package gets its file from the release, as everyone else will.
rm -f app.*
sudo -u maker makepkg --printsrcinfo > /fs/out/aur/.SRCINFO
sudo -u maker makepkg -si --noconfirm
code=0
sudo -u maker timeout -k 5 20 xvfb-run -a "$1" || code=$?
case "$code" in
  0 | 124 | 137) echo "It opens." ;;
  *) echo "::error::It installs, but it doesn't open (code $code). A missing part belongs in depends"; exit 1 ;;
esac
