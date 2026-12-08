#!/bin/sh
# Installs cos and its phone session on postmarketOS. Run on the phone,
# from a copy of this directory, with the cos binary next to it as ./cos:
#   sudo ./install.sh
set -eu
cd "$(dirname "$0")"
[ -f cos ] && install -m755 cos /usr/local/bin/cos
install -m755 cos-session /usr/local/bin/cos-session
# In Phosh (reached from cos's postmarketOS app): an app that goes back
# to cos, by logging out of Phosh.
install -Dm644 cos-return.desktop /usr/local/share/applications/cos-return.desktop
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
install -Dm644 60-cos-waydroid-pid.conf /etc/sysctl.d/60-cos-waydroid-pid.conf
sysctl -q -w kernel.pid_max=65535
# Android's newer Skia renderer aborts on some video frames (Douyin:
# "Unable to generate SkImage"), freezing Android's display; the older
# GLES one doesn't. Takes effect when Waydroid next starts.
p=/var/lib/waydroid/waydroid_base.prop
if [ -f "$p" ] && ! grep -q '^debug.renderengine.backend=' "$p"; then
	echo 'debug.renderengine.backend=gles' >> "$p"
fi
# Give Android a notch at the top, like the 6T's. Waydroid hides
# Android's status bar, so apps were told the top was 0 tall while
# Android's built-in status-bar height said otherwise: WeChat drew its
# header twice, and under the notch. Android keeps this setting, so this
# only matters after Android's data is reset; it needs Android running.
waydroid shell -- cmd overlay enable com.android.internal.display.cutout.emulation.hole 2>/dev/null || true
# "China direct" for the VPN: while it's up, China's IP ranges go
# straight out and the rest through the VPN (iproute2's ip loads the
# ranges in one go; BusyBox's can't). Chinese sites are looked up in
# China (AliDNS). The VPN app's switch writes to /var/lib/cos.
apk add -q iproute2
install -Dm644 china-ipv4.txt /usr/local/share/cos/china-ipv4.txt
install -Dm644 china-ipv6.txt /usr/local/share/cos/china-ipv6.txt
install -Dm755 70-cos-china-direct /etc/NetworkManager/dispatcher.d/70-cos-china-direct
install -Dm644 cos-china-dns.conf /etc/NetworkManager/dnsmasq.d/cos-china-dns.conf
# WARP over MASQUE (setup-warp-masque.sh creates the connection): the
# service running usque, started and stopped with the connection.
install -Dm644 cos-warp.service /etc/systemd/system/cos-warp.service
install -Dm755 71-cos-warp /etc/NetworkManager/dispatcher.d/71-cos-warp
ln -sf ../71-cos-warp /etc/NetworkManager/dispatcher.d/pre-up.d/71-cos-warp
ln -sf ../71-cos-warp /etc/NetworkManager/dispatcher.d/pre-down.d/71-cos-warp
# Reconnects the VPN when its tunnel stops carrying traffic.
install -Dm755 cos-warp-watchdog /usr/local/libexec/cos-warp-watchdog
install -Dm644 cos-warp-watchdog.service /etc/systemd/system/cos-warp-watchdog.service
systemctl daemon-reload 2>/dev/null || true
systemctl enable --now cos-warp-watchdog.service 2>/dev/null || true
u=${SUDO_USER:-cos}; install -d -o "$u" -g "$u" /var/lib/cos
# Camera photos also go to Android's gallery (for scanning QR codes from a
# photo in WeChat or Alipay): a root helper, allowed without a password.
install -Dm755 cos-android-photo /usr/local/libexec/cos-android-photo
echo "$u ALL=(root) NOPASSWD: /usr/local/libexec/cos-android-photo" > /tmp/cos-android-photo.sudoers
visudo -cqf /tmp/cos-android-photo.sudoers && install -m440 /tmp/cos-android-photo.sudoers /etc/sudoers.d/cos-android-photo
rm -f /tmp/cos-android-photo.sudoers
# The default time zone (Settings › General › Date & Time changes it).
[ -n "${TZ_DEFAULT:-Asia/Singapore}" ] && timedatectl set-timezone "${TZ_DEFAULT:-Asia/Singapore}"
echo "Installed. Log out of Phosh, then pick cos on the login screen."
