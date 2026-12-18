#!/bin/sh
# Build target/firn-VERSION-linux-x86_64.tar.gz in Docker: the game ready to run,
# with its menu entry, icon, licenses and install.sh, for people without Rust.
#
# It's built in Debian 12 so that it only needs that system's C library (glibc
# 2.36, from 2022) or a newer one. Built on your own machine it would need your
# machine's, which may be newer than other people's. Files the container writes
# go back to the repo folder's owner.
set -eu
cd "$(dirname "$0")/.."

# The repo folder's owner as uid:gid, as in android/build-apk.sh.
owner=$(ls -nd . | awk '{print $3 ":" $4}')
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
name="firn-$version-linux-x86_64"

docker run --rm \
    -v "$PWD":/root/src -w /root/src \
    -e OWNER="$owner" -e CARGO_TARGET_DIR=target/package \
    rust:1-bookworm \
    sh -c 'set -e
           apt-get update -qq
           apt-get install -y -qq --no-install-recommends \
               libx11-dev libxi-dev libgl1-mesa-dev libasound2-dev pkg-config >/dev/null
           rustup update stable >/dev/null 2>&1 && rustup default stable >/dev/null 2>&1
           cargo build --release; s=$?
           chown -R "$OWNER" target; exit $s'

stage="target/package/$name"
rm -rf "$stage"
mkdir -p "$stage/linux" "$stage/android" "$stage/assets/fonts"
install -m755 target/package/release/mines "$stage/mines"
install -m755 linux/install.sh "$stage/linux/install.sh"
install -m644 linux/mines.desktop "$stage/linux/mines.desktop"
install -m644 android/icon.svg "$stage/android/icon.svg"
install -m644 README.md LICENSE "$stage/"
# The fonts are built into the game, so their license goes with it.
install -m644 assets/fonts/OFL.txt assets/fonts/README.md "$stage/assets/fonts/"
tar -C target/package -czf "target/$name.tar.gz" "$name"
echo "Packaged: target/$name.tar.gz"
