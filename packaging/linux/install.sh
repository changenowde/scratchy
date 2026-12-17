#!/bin/sh
# Installiert Scratchy für den aktuellen Benutzer (ohne root).
#   ./install.sh               installieren bzw. aktualisieren
#   ./install.sh --uninstall   wieder entfernen
set -e

SRC="$(cd "$(dirname "$0")" && pwd)"
BIN_DIR="$HOME/.local/bin"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}"
APPS_DIR="$DATA_DIR/applications"
ICON_DIR="$DATA_DIR/icons/hicolor/256x256/apps"

if [ "$1" = "--uninstall" ]; then
    rm -f "$BIN_DIR/scratchy" \
          "$APPS_DIR/scratchy.desktop" \
          "$ICON_DIR/scratchy.png"
    echo "Scratchy wurde entfernt. Deine Notiz liegt weiter in $DATA_DIR/scratchy/."
    exit 0
fi

mkdir -p "$BIN_DIR" "$APPS_DIR" "$ICON_DIR"
install -m 755 "$SRC/scratchy" "$BIN_DIR/scratchy"
install -m 644 "$SRC/scratchy.png" "$ICON_DIR/scratchy.png"
sed "s|^Exec=.*|Exec=$BIN_DIR/scratchy|" \
    "$SRC/scratchy.desktop" > "$APPS_DIR/scratchy.desktop"

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$APPS_DIR" >/dev/null 2>&1 || true
fi

echo "Fertig! Scratchy ist jetzt in deinem Anwendungsmenü."
