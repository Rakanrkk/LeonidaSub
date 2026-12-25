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

require_cmd() {
    if ! command -v "$1" >/dev/null 2>&1; then
        echo "Required tool not found: $1" >&2
        exit 1
    fi
}

verify_sha256() {
    file="$1"
    sums="$2"
    asset="$3"
    expected="$(awk -v name="$asset" '$2 == name || $2 == "*" name { print $1; exit }' "$sums" | tr 'A-F' 'a-f')"
    [ -n "$expected" ] || { echo "Checksum entry missing for $asset" >&2; exit 1; }
    if command -v sha256sum >/dev/null 2>&1; then
        actual="$(sha256sum "$file" | awk '{print $1}' | tr 'A-F' 'a-f')"
    elif command -v shasum >/dev/null 2>&1; then
        actual="$(shasum -a 256 "$file" | awk '{print $1}' | tr 'A-F' 'a-f')"
    else
        echo "Neither sha256sum nor shasum found; cannot verify download." >&2
        exit 1
    fi
    [ "$actual" = "$expected" ] || { echo "SHA-256 mismatch for $asset" >&2; exit 1; }
}

while [ $# -gt 0 ]; do
    case "$1" in
        --yes|-y) YES=1 ;;
        --json) JSON=1 ;;
        --no-police) NO_POLICE=1 ;;
        --lang)
            shift
            [ $# -gt 0 ] && [ -n "$1" ] || { echo "Missing value for --lang" >&2; exit 2; }
            case "$1" in -*) echo "Invalid value for --lang: $1" >&2; exit 2 ;; esac
            LANGS="$1"
            ;;
        --prefix)
            shift
            [ $# -gt 0 ] && [ -n "$1" ] || { echo "Missing value for --prefix" >&2; exit 2; }
            case "$1" in -*) echo "Invalid value for --prefix: $1" >&2; exit 2 ;; esac
            PREFIX="$1"
            ;;
        --mods-folder)
            shift
            [ $# -gt 0 ] && [ -n "$1" ] || { echo "Missing value for --mods-folder" >&2; exit 2; }
            case "$1" in -*) echo "Invalid value for --mods-folder: $1" >&2; exit 2 ;; esac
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
if [ -n "$SCRIPT_DIR" ] && [ -x "$SCRIPT_DIR/leonidasub-pack" ] \
    && { [ -f "$SCRIPT_DIR/LeonidaSub.asi" ] || [ -f "$SCRIPT_DIR/pengvin/leonidasub/libleonidasub_pengvin.so" ]; }; then
    PACK_BIN="$SCRIPT_DIR/leonidasub-pack"
fi

TMP_DIR=""
cleanup() {
    if [ -n "$TMP_DIR" ] && [ -d "$TMP_DIR" ]; then
        rm -rf "$TMP_DIR"
    fi
}
trap cleanup EXIT INT TERM

if [ -z "$PACK_BIN" ]; then
    require_cmd curl
    TMP_DIR="$(mktemp -d "${TMPDIR:-/tmp}/leonidasub-install.XXXXXX")"
    BASE_URL="${LEONIDASUB_RELEASE_BASE_URL:-https://github.com/${REPO}/releases/latest/download}"
    SUMS_FILE="$TMP_DIR/SHA256SUMS.txt"
    case "$OS:$ARCH" in
        Linux:x86_64)
            require_cmd tar
            ASSET="LeonidaSub-linux-x64.tar.gz"
            curl -fsSL "${BASE_URL}/${ASSET}" -o "$TMP_DIR/$ASSET"
            curl -fsSL "${BASE_URL}/SHA256SUMS.txt" -o "$SUMS_FILE"
            verify_sha256 "$TMP_DIR/$ASSET" "$SUMS_FILE" "$ASSET"
            tar -xzf "$TMP_DIR/$ASSET" -C "$TMP_DIR"
            PACK_BIN="$TMP_DIR/leonidasub-pack"
            ;;
        Darwin:arm64|Darwin:aarch64)
            require_cmd unzip
            ASSET="LeonidaSub-macos-arm64.zip"
            curl -fsSL "${BASE_URL}/${ASSET}" -o "$TMP_DIR/$ASSET"
            curl -fsSL "${BASE_URL}/SHA256SUMS.txt" -o "$SUMS_FILE"
            verify_sha256 "$TMP_DIR/$ASSET" "$SUMS_FILE" "$ASSET"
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

"$PACK_BIN" "$@"
