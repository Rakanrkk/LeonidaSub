#!/bin/sh
set -eu

REPO="Rakanrkk/LeonidaSub"
YES=0
JSON=0
LANGS=""
PREFIX=""
MODS_FOLDER=""
NO_POLICE=0

usage() {
    cat <<'EOF'
Usage: install.sh [OPTIONS]

Options:
  --yes, -y               Non-interactive mode
  --lang <locale,...>     Community subtitle locales to fetch (e.g. ko,ru,zh-Hant)
  --prefix <dir>          Wine/Proton prefix path
  --mods-folder <dir>     Explicit mods or PengVIn mods folder
  --no-police             Skip police scanner database
  --json                  Emit JSON output from leonidasub-pack
  -h, --help              Show this help
EOF
}

while [ $# -gt 0 ]; do
    case "$1" in
        --yes|-y) YES=1 ;;
        --json) JSON=1 ;;
        --no-police) NO_POLICE=1 ;;
        --lang)
            shift
            [ $# -gt 0 ] || { echo "Missing value for --lang" >&2; exit 2; }
            LANGS="$1"
            ;;
        --prefix)
            shift
            [ $# -gt 0 ] || { echo "Missing value for --prefix" >&2; exit 2; }
            PREFIX="$1"
            ;;
        --mods-folder)
            shift
            [ $# -gt 0 ] || { echo "Missing value for --mods-folder" >&2; exit 2; }
            MODS_FOLDER="$1"
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            echo "Unknown option: $1" >&2
            usage >&2
            exit 2
            ;;
    esac
    shift
done

OS="$(uname -s)"
ARCH="$(uname -m)"
SCRIPT_DIR=""
if [ -n "${0:-}" ] && [ -f "$0" ]; then
    SCRIPT_DIR="$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)"
fi

if [ -n "$PREFIX" ]; then
    export WINEPREFIX="$PREFIX"
fi

PACK_BIN=""
if [ -n "$SCRIPT_DIR" ] && [ -x "$SCRIPT_DIR/leonidasub-pack" ]; then
    PACK_BIN="$SCRIPT_DIR/leonidasub-pack"
elif command -v leonidasub-pack >/dev/null 2>&1; then
    PACK_BIN="$(command -v leonidasub-pack)"
fi

TMP_DIR=""
cleanup() {
    if [ -n "$TMP_DIR" ] && [ -d "$TMP_DIR" ]; then
        rm -rf "$TMP_DIR"
    fi
}
trap cleanup EXIT

if [ -z "$PACK_BIN" ]; then
    TMP_DIR="$(mktemp -d "${TMPDIR:-/tmp}/leonidasub-install.XXXXXX")"
    case "$OS:$ARCH" in
        Linux:x86_64)
            ASSET="LeonidaSub-linux-x64.tar.gz"
            URL="https://github.com/${REPO}/releases/latest/download/${ASSET}"
            curl -fsSL "$URL" -o "$TMP_DIR/$ASSET"
            tar -xzf "$TMP_DIR/$ASSET" -C "$TMP_DIR"
            PACK_BIN="$TMP_DIR/leonidasub-pack"
            ;;
        Darwin:arm64|Darwin:aarch64)
            ASSET="LeonidaSub-macos-arm64.zip"
            URL="https://github.com/${REPO}/releases/latest/download/${ASSET}"
            curl -fsSL "$URL" -o "$TMP_DIR/$ASSET"
            unzip -q "$TMP_DIR/$ASSET" -d "$TMP_DIR"
            PACK_BIN="$TMP_DIR/leonidasub-pack"
            ;;
        *)
            echo "Unsupported platform for install.sh: ${OS}/${ARCH}" >&2
            exit 1
            ;;
    esac
    chmod +x "$PACK_BIN"
fi

set -- install
if [ -n "$MODS_FOLDER" ]; then
    set -- "$@" "$MODS_FOLDER"
fi
if [ "$YES" -eq 1 ]; then
    set -- "$@" --yes
fi
if [ -n "$LANGS" ]; then
    set -- "$@" --lang "$LANGS"
fi
if [ "$NO_POLICE" -eq 1 ]; then
    set -- "$@" --no-police
fi
if [ "$JSON" -eq 1 ]; then
    set -- "$@" --json
fi

exec "$PACK_BIN" "$@"
