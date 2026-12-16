#!/bin/sh
# Builds Quire and installs it for the current user (~/.local/bin and a desktop entry).
# Pass --default to make it the default app for .docx, .odt and .doc files.
set -e
cd "$(dirname "$0")/.."
cargo build --release -p quire --features tooling   # tooling: the UI inspector `quire mcp` drives
install -Dm755 target/release/quire "$HOME/.local/bin/quire"
install -Dm644 packaging/quire.desktop "$HOME/.local/share/applications/quire.desktop"
update-desktop-database "$HOME/.local/share/applications" 2>/dev/null || true
if [ "$1" = "--default" ]; then
    for m in application/vnd.openxmlformats-officedocument.wordprocessingml.document application/vnd.oasis.opendocument.text application/msword; do
        xdg-mime default quire.desktop "$m"
    done
fi
echo "Installed: $HOME/.local/bin/quire"
