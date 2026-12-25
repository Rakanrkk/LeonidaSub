#!/bin/sh
set -eu

DIR="$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)"

if [ -x "$DIR/leonidasub-setup" ]; then
    exec "$DIR/leonidasub-setup"
fi

if [ -x "$DIR/install.sh" ]; then
    if osascript -e 'display dialog "Install or update LeonidaSub for Florida Driving Sim / WinMac?" with title "LeonidaSub Setup" buttons {"Cancel", "Install"} default button "Install"' >/dev/null 2>&1; then
        if "$DIR/install.sh" --yes; then
            osascript -e 'display dialog "LeonidaSub installation complete." with title "LeonidaSub Setup" buttons {"OK"} default button "OK"' >/dev/null 2>&1 || true
        else
            osascript -e 'display dialog "LeonidaSub installation failed. Check the terminal output for details." with title "LeonidaSub Setup" buttons {"OK"} default button "OK"' >/dev/null 2>&1 || true
            exit 1
        fi
    fi
    exit 0
fi

osascript -e 'display dialog "leonidasub-setup and install.sh were not found beside this launcher." with title "LeonidaSub Setup" buttons {"OK"} default button "OK"' >/dev/null 2>&1 || true
exit 1
