#!/bin/sh
set -eu

DIR="$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)"

if [ -x "$DIR/leonidasub-setup" ]; then
    exec "$DIR/leonidasub-setup"
fi

if [ -x "$DIR/install.sh" ]; then
    if osascript -e 'display dialog "Install or update LeonidaSub for Florida Driving Sim / WinMac?" with title "LeonidaSub Setup" buttons {"Cancel", "Install"} default button "Install"' >/dev/null 2>&1; then
        "$DIR/install.sh" --yes
        osascript -e 'display dialog "LeonidaSub installation complete." with title "LeonidaSub Setup" buttons {"OK"} default button "OK"' >/dev/null 2>&1 || true
    fi
    exit 0
fi

osascript -e 'display dialog "leonidasub-setup and install.sh were not found beside this launcher." with title "LeonidaSub Setup" buttons {"OK"} default button "OK"' >/dev/null 2>&1 || true
exit 1
