#!/bin/sh
# crewdiary installer (Linux/macOS): installs binary + desktop entry where possible
set -e
DIR="$(cd "$(dirname "$0")" && pwd)"
BIN="$HOME/.local/bin"; mkdir -p "$BIN"
cp "$DIR/crewdiary" "$BIN/crewdiary"; chmod +x "$BIN/crewdiary"
if [ "$(uname)" = "Linux" ]; then
  mkdir -p "$HOME/.local/share/applications"
  cat > "$HOME/.local/share/applications/crewdiary.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=crewdiary
Comment=The diary your AI agents write for you
Exec=$BIN/crewdiary app
Terminal=false
Categories=Office;ProjectManagement;
EOF
fi
echo "Installed. Run: crewdiary app   (add $BIN to PATH if needed)"
