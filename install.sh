#!/bin/sh
# Installs the latest Quire build into ~/.local (binary, CLI and desktop entry).
#
#   gh api -H 'Accept: application/vnd.github.raw' repos/dommcdev/quire/contents/install.sh | sh
#
# QUIRE_VERSION=v0.1.0 picks a release (default: nightly, the latest build of main).
# QUIRE_DEFAULT=1 also makes Quire the default app for .docx, .odt and .doc files.
set -eu

REPO=dommcdev/quire
TAG=${QUIRE_VERSION:-nightly}
ASSET=quire-x86_64-linux.tar.gz
BIN="$HOME/.local/bin"
APPS="$HOME/.local/share/applications"

[ "$(uname -m)" = x86_64 ] || { echo "quire: only x86_64 Linux builds are published" >&2; exit 1; }

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

echo "Downloading Quire ($TAG)…"
if command -v gh >/dev/null 2>&1 && gh auth status >/dev/null 2>&1; then
    gh release download "$TAG" --repo "$REPO" --pattern "$ASSET" --dir "$tmp"
else
    # Works once the repository is public.
    curl -fL --progress-bar -o "$tmp/$ASSET" "https://github.com/$REPO/releases/download/$TAG/$ASSET" || {
        echo "quire: download failed. The repository is private: install the GitHub CLI and run 'gh auth login'." >&2
        exit 1
    }
fi

tar -xzf "$tmp/$ASSET" -C "$tmp"
mkdir -p "$BIN" "$APPS"
install -m755 "$tmp/quire/quire" "$BIN/quire"
install -m755 "$tmp/quire/quire-cli" "$BIN/quire-cli"
sed "s|^Exec=quire|Exec=$BIN/quire|" "$tmp/quire/quire.desktop" > "$APPS/quire.desktop"
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$APPS" 2>/dev/null || true

if [ "${QUIRE_DEFAULT:-0}" = 1 ]; then
    for m in application/vnd.openxmlformats-officedocument.wordprocessingml.document \
             application/vnd.oasis.opendocument.text application/msword; do
        xdg-mime default quire.desktop "$m"
    done
fi

echo "Installed Quire $(cut -c1-7 "$tmp/quire/VERSION") to $BIN/quire"
case ":$PATH:" in
    *":$BIN:"*) ;;
    *) echo "Note: $BIN is not on your PATH." ;;
esac
if ! ls /usr/share/hunspell/*.dic >/dev/null 2>&1 && ! ls "$HOME/.local/share/hunspell/"*.dic >/dev/null 2>&1; then
    echo "Tip: install a Hunspell dictionary for spell check (Arch: sudo pacman -S hunspell-en_us)."
fi
