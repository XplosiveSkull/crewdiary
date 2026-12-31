#!/bin/sh
# crewdiary installer (Linux/macOS): installs binary + desktop entry where possible
set -e
DIR="$(cd "$(dirname "$0")" && pwd)"
BIN="$HOME/.local/bin"; mkdir -p "$BIN"
if [ -f "$DIR/crewdiary" ]; then
  cp "$DIR/crewdiary" "$BIN/crewdiary"
else
  # Download mode: fetch the latest ready-made release, then set up.
  case "$(uname)-$(uname -m)" in
    Linux-x86_64) ASSET=crewdiary-linux-x86_64.tar.gz ;;
    Darwin-arm64) ASSET=crewdiary-macos-arm64.tar.gz ;;
    Darwin-x86_64) ASSET=crewdiary-macos-x86_64.tar.gz ;;
    *) echo "No ready-made crewdiary for this machine yet. Try: npx crewdiary setup"; exit 1 ;;
  esac
  TMP="$(mktemp -d)"
  curl -fsSL "https://github.com/XplosiveSkull/crewdiary/releases/latest/download/$ASSET" -o "$TMP/$ASSET"
  tar -xzf "$TMP/$ASSET" -C "$TMP"
  cp "$TMP/crewdiary" "$BIN/crewdiary"
  rm -rf "$TMP"
fi
chmod +x "$BIN/crewdiary"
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
echo "Installed. Next: crewdiary setup   (connect your crew; add $BIN to PATH if needed)"
