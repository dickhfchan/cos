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
# The Browser (Servo) is left out unless BROWSER=1: with it, the build
# compiles SpiderMonkey and WebRender too and takes much longer.
#
# ALPINE picks the Alpine release to build against; it should match the
# postmarketOS release on the phone (v26.06 is Alpine 3.24; edge is edge).
set -eu
alpine=${ALPINE:-3.24}
cd "$(dirname "$0")/.."
browser=${BROWSER:-0}
# Browser builds get their own container and target dir, so a quick build
# can run while a long Servo build is going.
suffix=$([ "$browser" = 1 ] && echo -browser || true)
name=cos-pmos-build$suffix
# The build tools are installed once and kept in this image, so rebuilds
# start straight away.
image=cos-pmos-builder:$alpine
docker image inspect "$image" >/dev/null 2>&1 || image=alpine:$alpine
docker rm -f "$name" >/dev/null 2>&1 || true
# A Servo build can use more memory than the VM has. Cap the container's RAM
# (the rest pages to swap) so the VM itself stays up; see the colima swap
# file in docs. MEM and SWAP override.
limits=
[ "$browser" = 1 ] && limits="--memory ${MEM:-6g} --memory-swap ${SWAP:-20g}"
docker run -d --name "$name" --platform linux/arm64 $limits \
    -v "cos-target-$alpine$suffix":/target -v cos-cargo:/root/.cargo "$image" sleep 21600 >/dev/null
trap 'docker rm -f "$name" >/dev/null 2>&1' EXIT
docker exec "$name" apk add -q rust cargo pkgconf build-base clang-dev linux-headers \
    wayland-dev libxkbcommon-dev fontconfig-dev freetype-dev alsa-lib-dev mesa-dev \
    expat-dev libinput-dev eudev-dev git
if [ "$browser" = 1 ]; then
    # What Servo's SpiderMonkey (mozjs) build needs.
    docker exec "$name" apk add -q bash python3 m4 llvm llvm-dev lld clang-static \
        zlib-dev libffi-dev openssl-dev perl gn ninja-build cmake
fi
docker commit "$name" "cos-pmos-builder:$alpine" >/dev/null 2>&1 || true
docker exec "$name" mkdir -p /build
# Only tracked and new (not ignored) files: the source, not target/.
{ git ls-files; git ls-files --others --exclude-standard; } | tar -cf - -T - | docker exec -i "$name" tar -xf - -C /build
flags="--release --no-default-features --features camera"
# SpiderMonkey's C++ needs about 2 GB per compile job: only 2 fit in an
# 8 GB VM (JOBS overrides). Cargo's -j also limits mozjs's own make.
[ "$browser" = 1 ] && flags="--release -j ${JOBS:-2}"
if [ "${1:-}" = test ]; then
    docker exec -w /build -e CARGO_TARGET_DIR=/target "$name" cargo test $flags
fi
docker exec -w /build -e CARGO_TARGET_DIR=/target "$name" cargo build $flags
docker cp "$name":/target/release/cos "./cos-aarch64$suffix"
echo "built ./cos-aarch64$suffix"
