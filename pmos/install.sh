#!/bin/sh
# Installs cos and its phone session on postmarketOS. Run on the phone,
# from a copy of this directory, with the cos binary next to it as ./cos:
#   sudo ./install.sh
set -eu
cd "$(dirname "$0")"
[ -f cos ] && install -m755 cos /usr/local/bin/cos
install -m755 cos-session /usr/local/bin/cos-session
# The Camera app reads libcamera cameras through GStreamer.
apk add -q gstreamer-tools libcamera-gstreamer
install -Dm755 cos-session-run /usr/local/libexec/cos-session-run
install -Dm644 phoc.ini /usr/local/share/cos/phoc.ini
install -Dm644 cos.desktop /usr/share/wayland-sessions/cos.desktop
install -Dm644 50-cos-timedate.rules /etc/polkit-1/rules.d/50-cos-timedate.rules
# Let Waydroid (Android apps) through the firewall: its DHCP, DNS and
# traffic on waydroid0. Applied now, and at every boot.
install -Dm644 60_waydroid.nft /etc/nftables.d/60_waydroid.nft
nft -f /etc/nftables.d/60_waydroid.nft 2>/dev/null || true
# The default time zone (Settings › General › Date & Time changes it).
[ -n "${TZ_DEFAULT:-Asia/Singapore}" ] && timedatectl set-timezone "${TZ_DEFAULT:-Asia/Singapore}"
echo "Installed. Log out of Phosh, then pick cos on the login screen."
