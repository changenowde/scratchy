#!/bin/sh
# Baut Scratchy und installiert es für den aktuellen Benutzer (ohne root).
#   ./install.sh               bauen und installieren bzw. aktualisieren
#   ./install.sh --uninstall   wieder entfernen (deine Notiz bleibt erhalten)
set -e

cd "$(dirname "$0")"
BIN_DIR="$HOME/.local/bin"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}"
APPS_DIR="$DATA_DIR/applications"
ICON_DIR="$DATA_DIR/icons/hicolor/256x256/apps"

if [ "$1" = "--uninstall" ]; then
    rm -f "$BIN_DIR/scratchy" "$APPS_DIR/scratchy.desktop" "$ICON_DIR/scratchy.png"
    echo "Scratchy wurde entfernt. Deine Notiz liegt weiter in $DATA_DIR/scratchy/."
    exit 0
fi

if ! command -v cargo >/dev/null 2>&1; then
    echo "cargo fehlt. Rust installieren: https://rustup.rs" >&2
    exit 1
fi

cargo build --release --locked
mkdir -p "$BIN_DIR" "$APPS_DIR" "$ICON_DIR"
install -m 755 target/release/scratchy "$BIN_DIR/scratchy"
install -m 644 assets/icon-256.png "$ICON_DIR/scratchy.png"
sed "s|^Exec=.*|Exec=$BIN_DIR/scratchy|" packaging/linux/scratchy.desktop > "$APPS_DIR/scratchy.desktop"

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$APPS_DIR" >/dev/null 2>&1 || true
fi

echo "Fertig! Scratchy liegt in $BIN_DIR/scratchy."
