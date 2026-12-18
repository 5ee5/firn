#!/bin/sh
# Install Firn for your user: the game in ~/.local/bin, its icon, and an
# entry in the program list. Run it again after pulling to update. From a
# release package it installs the game that came in it; from a checkout it
# builds it first.
# `linux/install.sh --uninstall` removes all three; your records and
# settings in ~/.local/share/mines stay.
set -eu
cd "$(dirname "$0")/.."
data="${XDG_DATA_HOME:-$HOME/.local/share}"
bin="$HOME/.local/bin/mines"
icon="$data/icons/hicolor/scalable/apps/mines.svg"
entry="$data/applications/mines.desktop"

if [ "${1:-}" = "--uninstall" ]; then
    rm -f "$bin" "$icon" "$entry"
else
    # A release package comes with the game already built; a checkout builds it.
    if [ -x mines ]; then
        built=mines
    else
        cargo build --release
        built=target/release/mines
    fi
    install -Dm755 "$built" "$bin"
    install -Dm644 android/icon.svg "$icon"
    mkdir -p "$(dirname "$entry")"
    sed "s|^Exec=.*|Exec=$bin|" linux/mines.desktop > "$entry"
    chmod 644 "$entry"
fi

# Tell the desktop the list changed, with whichever tool it has.
update-desktop-database "$data/applications" 2>/dev/null || true
for tool in kbuildsycoca6 kbuildsycoca5; do
    if command -v "$tool" >/dev/null; then
        "$tool" >/dev/null 2>&1 || true
        break
    fi
done
