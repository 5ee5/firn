#!/bin/sh
# Build target/android-artifacts/release/apk/firn-VERSION.apk, signed with your own
# key, for giving to other people. (build-apk.sh signs with a debug key, which is
# fine for your own phone and nothing else.) Extra arguments go to
# `cargo quad-apk build --release`.
#
# The key is $MINES_KEYSTORE (default ~/.config/mines-android/release.keystore).
# The first run makes it and asks for a password to protect it; later runs ask
# for that password. Keep the file and the password safe, and keep a copy
# somewhere else: Android only installs an update over an app signed with the
# same key, so without them nobody can update, only uninstall and lose their
# records.
#
# For scripts, MINES_KEYSTORE_PASSWORD gives the password in place of the prompt.
set -eu
cd "$(dirname "$0")/.."

# The repo folder's owner as uid:gid, as in build-apk.sh.
owner=$(ls -nd . | awk '{print $3 ":" $4}')

# Who ran the script, and their home. Under sudo that's $SUDO_USER, not root.
if [ "$(id -u)" -eq 0 ] && [ -n "${SUDO_USER:-}" ] && [ "$SUDO_USER" != root ]; then
    case "$SUDO_USER" in
        -* | *[!A-Za-z0-9._-]*)
            echo "sign-apk.sh: unexpected SUDO_USER '$SUDO_USER'" >&2
            exit 1
            ;;
    esac
    # Safe to expand: the name is only letters, digits, dots, dashes and underscores.
    home=$(eval "echo ~$SUDO_USER")
    config="$home/.config"
    me="${SUDO_UID:-$(id -u "$SUDO_USER")}:${SUDO_GID:-$(id -g "$SUDO_USER")}"
else
    home="$HOME"
    config="${XDG_CONFIG_HOME:-$home/.config}"
    me="$(id -u):$(id -g)"
fi
keystore="${MINES_KEYSTORE:-$config/mines-android/release.keystore}"
case "$keystore" in
    /*) ;;
    *) keystore="$PWD/$keystore" ;;
esac
keys=$(dirname "$keystore")
name=$(basename "$keystore")
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
out="target/android-artifacts/release/apk"

# The password, asked for before the long build, not after it.
ask() {
    printf '%s' "$1" >&2
    stty -echo 2>/dev/null || true
    IFS= read -r answer || answer=""
    stty echo 2>/dev/null || true
    echo >&2
    printf '%s' "$answer"
}
password="${MINES_KEYSTORE_PASSWORD:-}"
if [ -z "$password" ]; then
    if [ -f "$keystore" ]; then
        password=$(ask "Password for $keystore: ")
    else
        echo "No key yet: making $keystore." >&2
        password=$(ask "Choose a password for it (6 characters or more): ")
        again=$(ask "The same again: ")
        if [ "$password" != "$again" ]; then
            echo "sign-apk.sh: the two didn't match" >&2
            exit 1
        fi
    fi
fi
if [ "${#password}" -lt 6 ]; then
    echo "sign-apk.sh: the password must be 6 characters or more" >&2
    exit 1
fi

./android/build-apk.sh --nosign "$@"

if [ ! -d "$keys" ]; then
    mkdir -p "$keys"
    chown "$me" "$keys"
fi

# Make the key if there isn't one, then align, sign and check the APK. The
# password goes in through the environment, so it's never on a command line.
KEYSTORE_PASSWORD="$password" docker run --rm \
    -v "$PWD":/root/src -v "$keys":/keys -w /root/src \
    -e KEYSTORE_PASSWORD -e OWNER="$owner" -e KEY_OWNER="$me" \
    -e KEYSTORE="/keys/$name" -e OUT="$out" -e VERSION="$version" \
    mines-apk \
    sh -c 'set -e
           PATH="$PATH:$(ls -d /opt/android-sdk-linux/build-tools/* | tail -n 1)"
           if [ ! -f "$KEYSTORE" ]; then
               keytool -genkeypair -keystore "$KEYSTORE" -storetype PKCS12 -alias firn \
                   -keyalg RSA -keysize 4096 -validity 10000 -dname "CN=Firn" \
                   -storepass:env KEYSTORE_PASSWORD
               chown "$KEY_OWNER" "$KEYSTORE"
               chmod 600 "$KEYSTORE"
           fi
           zipalign -f -p 4 "$OUT/mines.apk" "$OUT/aligned.apk"
           apksigner sign --ks "$KEYSTORE" --ks-key-alias firn \
               --ks-pass env:KEYSTORE_PASSWORD --out "$OUT/firn-$VERSION.apk" "$OUT/aligned.apk"
           rm -f "$OUT/aligned.apk" "$OUT/mines.apk"
           apksigner verify --print-certs "$OUT/firn-$VERSION.apk" | head -n 2
           chown -R "$OWNER" target'

echo "Signed: $out/firn-$version.apk"
