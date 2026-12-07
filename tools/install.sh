#!/bin/sh
# lyrn installer for macOS and Linux:
#   curl -fsSL https://raw.githubusercontent.com/lacodda/lyrn/main/tools/install.sh | sh
set -eu

REPO="lacodda/lyrn"

case "$(uname -s)-$(uname -m)" in
    Linux-x86_64) TARGET="x86_64-unknown-linux-gnu" ;;
    Darwin-arm64) TARGET="aarch64-apple-darwin" ;;
    # Git Bash, MSYS2 and Cygwin run this script happily on Windows, where it
    # has no business being: the Windows build is installed by install.ps1.
    # Saying so beats the generic "no prebuilt binary" dead end, since a
    # Windows release does exist - just not for this installer.
    MINGW*|MSYS*|CYGWIN*)
        echo "This is the macOS/Linux installer, but you are on Windows ($(uname -s))." >&2
        echo "Install with PowerShell instead:" >&2
        echo "  irm https://raw.githubusercontent.com/$REPO/main/tools/install.ps1 | iex" >&2
        exit 1
        ;;
    *)
        echo "No prebuilt binary for $(uname -s)/$(uname -m); install with: cargo install lyrn" >&2
        exit 1
        ;;
esac

# Where the releases are: GitHub's page of them, unless LYRN_RELEASES_URL
# names another - a mirror, or the test that serves a release from the
# machine it runs on.
RELEASES="${LYRN_RELEASES_URL:-https://github.com/$REPO/releases}"

# The tag comes from the /releases/latest redirect rather than the REST API:
# unauthenticated API calls are capped at 60 per hour per IP, and an installer
# that fails because someone else on the same address ran it is no installer.
# LYRN_VERSION pins a specific release.
TAG="${LYRN_VERSION:-}"
if [ -z "$TAG" ]; then
    LOCATION=$(curl -fsSLI -o /dev/null -w '%{url_effective}' "$RELEASES/latest" || true)
    TAG="${LOCATION##*/}"
fi
case "$TAG" in
    v[0-9]*) ;;
    *)
        echo "Cannot resolve the latest release of $REPO - set LYRN_VERSION to a release tag (vX.Y.Z)" >&2
        exit 1
        ;;
esac

NAME="lyrn-$TAG-$TARGET"
URL="$RELEASES/download/$TAG/$NAME.tar.gz"
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

echo "Downloading $URL"
curl -fsSL "$URL" | tar xz -C "$TMP"

BIN_DIR="${LYRN_INSTALL_DIR:-$HOME/.local/bin}"
mkdir -p "$BIN_DIR"
install -m 755 "$TMP/$NAME/lyrn" "$BIN_DIR/lyrn"
echo "Installed lyrn $TAG to $BIN_DIR/lyrn"

# LYRN_NO_PATH: an install into a scratch directory - `lyrn check --release
# --install`, which proves the installer works - has no PATH to talk about.
if [ -z "${LYRN_NO_PATH:-}" ]; then
    case ":$PATH:" in
        *":$BIN_DIR:"*) ;;
        *) echo "Note: add $BIN_DIR to your PATH." ;;
    esac
fi
