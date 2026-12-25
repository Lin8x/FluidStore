# Builds and tries the Linux app without touching the computer it runs on.
# scripts/box.sh uses it.
FROM ubuntu:24.04
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
  build-essential pkg-config curl file ca-certificates xdg-utils patchelf libssl-dev libwebkit2gtk-4.1-dev libgtk-3-dev \
  librsvg2-dev libayatana-appindicator3-dev cmake xvfb xdotool imagemagick dbus-x11 flatpak desktop-file-utils fonts-noto-core \
  openbox nodejs git gnupg && rm -rf /var/lib/apt/lists/*
