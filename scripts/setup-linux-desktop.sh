#!/bin/sh
# Sets up a Linux desktop (Ubuntu 24.04+ / Debian 12+) to run cos with
# Waydroid, so cos's WhatsApp icon opens the real Android WhatsApp.
#
#   scripts/setup-linux-desktop.sh deps       # build tools + libraries for cos
#   scripts/setup-linux-desktop.sh waydroid   # Waydroid + Android (asks for sudo)
#   scripts/setup-linux-desktop.sh whatsapp   # download WhatsApp's APK to ~/Downloads
#   scripts/setup-linux-desktop.sh all        # all three
#
# Then: `cargo run --release` and tap WhatsApp (it installs the APK the
# first time). See docs/waydroid-desktop.md.
set -eu

deps() {
    sudo apt-get update
    sudo apt-get install -y build-essential pkg-config clang curl git \
        libwayland-dev libxkbcommon-dev libfontconfig-dev libfreetype-dev \
        libasound2-dev libudev-dev libinput-dev libexpat1-dev libdbus-1-dev \
        fonts-inter fonts-noto-core fonts-noto-color-emoji
    if ! command -v cargo >/dev/null; then
        echo "Rust isn't installed: get it from https://rustup.rs, then rerun."
    fi
}

waydroid() {
    # Waydroid's own apt repository (what https://repo.waydro.id sets up).
    . /etc/os-release
    codename=${UBUNTU_CODENAME:-${VERSION_CODENAME:-}}
    sudo curl -fsS --proto =https https://repo.waydro.id/waydroid.gpg -o /usr/share/keyrings/waydroid.gpg
    echo "deb [signed-by=/usr/share/keyrings/waydroid.gpg] https://repo.waydro.id/ $codename main" |
        sudo tee /etc/apt/sources.list.d/waydroid.list >/dev/null
    sudo apt-get update
    sudo apt-get install -y waydroid
    # Downloads Android (about 1 GB). On ARM machines without 32-bit support
    # (e.g. Apple Silicon VMs) Waydroid picks 64-bit-only images itself.
    sudo waydroid init
    sudo systemctl enable --now waydroid-container
    # Each Android app in its own window, so closing it returns to cos.
    echo "Start Android once with: waydroid session start &"
    echo "then: waydroid prop set persist.waydroid.multi_windows true"
}

whatsapp() {
    mkdir -p "$HOME/Downloads"
    # WhatsApp's official APK; resumes if the connection drops.
    for _ in 1 2 3 4 5 6 7 8 9 10; do
        curl -fL --http1.1 -C - -o "$HOME/Downloads/WhatsApp.apk" \
            https://www.whatsapp.com/android/current/WhatsApp.apk && break
        sleep 2
    done
    ls -la "$HOME/Downloads/WhatsApp.apk"
}

case "${1:-all}" in
    deps) deps ;;
    waydroid) waydroid ;;
    whatsapp) whatsapp ;;
    all) deps; waydroid; whatsapp ;;
    *) echo "usage: $0 [deps|waydroid|whatsapp|all]"; exit 1 ;;
esac
