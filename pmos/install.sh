#!/bin/sh
# Installs cos and its phone session on postmarketOS. Run on the phone,
# from a copy of this directory, with the cos binary next to it as ./cos:
#   sudo ./install.sh
set -eu
cd "$(dirname "$0")"
[ -f cos ] && install -m755 cos /usr/local/bin/cos
install -m755 cos-session /usr/local/bin/cos-session
install -Dm755 cos-session-run /usr/local/libexec/cos-session-run
install -Dm644 phoc.ini /usr/local/share/cos/phoc.ini
install -Dm644 cos.desktop /usr/share/wayland-sessions/cos.desktop
echo "Installed. Log out of Phosh, then pick cos on the login screen."
