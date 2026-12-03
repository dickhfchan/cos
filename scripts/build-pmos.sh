#!/bin/sh
# Builds cos for postmarketOS (Alpine Linux, musl, aarch64) in a container,
# and copies the binary to ./cos-aarch64.
#
#   scripts/build-pmos.sh            # build
#   scripts/build-pmos.sh test       # also run the tests
#
# Needs Docker that can run arm64 containers: an arm64 Mac with
# `colima start --arch aarch64` (or Docker Desktop), an arm64 Linux box, or
# x86 Linux with qemu-user binfmt (slow). The Cargo cache and target dir are
# kept in the volumes cos-cargo and cos-target-<release>, so rebuilds are quick.
# The Browser (Servo) is left out: it's a much bigger build.
#
# ALPINE picks the Alpine release to build against; it should match the
# postmarketOS release on the phone (v26.06 is Alpine 3.24; edge is edge).
set -eu
alpine=${ALPINE:-3.24}
cd "$(dirname "$0")/.."
name=cos-pmos-build
docker rm -f "$name" >/dev/null 2>&1 || true
docker run -d --name "$name" --platform linux/arm64 \
    -v "cos-target-$alpine":/target -v cos-cargo:/root/.cargo "alpine:$alpine" sleep 7200 >/dev/null
trap 'docker rm -f "$name" >/dev/null 2>&1' EXIT
docker exec "$name" apk add -q rust cargo pkgconf build-base clang-dev linux-headers \
    wayland-dev libxkbcommon-dev fontconfig-dev freetype-dev alsa-lib-dev mesa-dev \
    expat-dev libinput-dev eudev-dev git
docker exec "$name" mkdir -p /build
# Only tracked and new (not ignored) files: the source, not target/.
{ git ls-files; git ls-files --others --exclude-standard; } | tar -cf - -T - | docker exec -i "$name" tar -xf - -C /build
flags="--release --no-default-features --features camera"
if [ "${1:-}" = test ]; then
    docker exec -w /build -e CARGO_TARGET_DIR=/target "$name" cargo test $flags
fi
docker exec -w /build -e CARGO_TARGET_DIR=/target "$name" cargo build $flags
docker cp "$name":/target/release/cos ./cos-aarch64
echo "built ./cos-aarch64"
