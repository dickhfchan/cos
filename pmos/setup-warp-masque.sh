#!/bin/sh
# Sets up Cloudflare WARP over MASQUE (HTTP/3) as cos's VPN, with usque
# (github.com/Diniboy1123/usque): for where WireGuard to WARP is blocked,
# as in China. Run on the phone, after install.sh:
#   sudo ./setup-warp-masque.sh /path/to/usque /path/to/config.json
# where config.json comes from `usque register`.
#
# Makes a NetworkManager tun connection "Cloudflare WARP" (device
# cos-warp): the tunnel's addresses, all traffic routed into it (China's
# ranges excepted, see 70-cos-china-direct) and Cloudflare's DNS. While
# it's up, cos-warp.service runs usque to carry the traffic. An existing
# WireGuard "Cloudflare WARP" is kept as "WARP (WireGuard)".
set -e
usque=${1:?usage: setup-warp-masque.sh USQUE CONFIG.json}
config=${2:?usage: setup-warp-masque.sh USQUE CONFIG.json}

install -Dm755 "$usque" /usr/local/libexec/usque
install -Dm600 "$config" /etc/cos/usque.json

# The tunnel's own addresses, from usque's config.
field() { sed -n "s/.*\"$1\": *\"\([^\"]*\)\".*/\1/p" /etc/cos/usque.json | head -1; }
ip4=$(field ipv4)
ip6=$(field ipv6)
[ -n "$ip4" ] || { echo "no ipv4 in $config" >&2; exit 1; }

# Keep a WireGuard WARP under another name.
if [ "$(nmcli -g connection.type connection show "Cloudflare WARP" 2>/dev/null)" = wireguard ]; then
	nmcli connection modify "Cloudflare WARP" connection.id "WARP (WireGuard)"
fi
nmcli connection delete "Cloudflare WARP" >/dev/null 2>&1 || true

set -- ipv6.method disabled
[ -n "$ip6" ] && set -- ipv6.method manual ipv6.addresses "$ip6/128" ipv6.never-default yes \
	ipv6.routes "::/1, 8000::/1" ipv6.dns "2606:4700:4700::1111" ipv6.dns-priority -50
nmcli connection add type tun con-name "Cloudflare WARP" ifname cos-warp autoconnect no \
	tun.mode tun tun.owner 0 \
	ipv4.method manual ipv4.addresses "$ip4/32" ipv4.never-default yes \
	ipv4.routes "0.0.0.0/1, 128.0.0.0/1" ipv4.dns "1.1.1.1 1.0.0.1" ipv4.dns-priority -50 ipv4.dns-search "~." \
	"$@" >/dev/null
echo "Set up. Turn it on with the VPN switch in cos (Settings or the VPN app)."
