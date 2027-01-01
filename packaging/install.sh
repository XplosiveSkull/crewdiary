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
    *) echo "No ready-made crewdiary for this machine yet. Try: cargo install crewdiary (developers), or see https://github.com/XplosiveSkull/crewdiary/releases"; exit 1 ;;
  esac
  TMP="$(mktemp -d)"
  trap 'rm -rf "$TMP"' EXIT INT TERM
  BASE="https://github.com/XplosiveSkull/crewdiary/releases/latest/download"
  curl -fsSL "$BASE/$ASSET" -o "$TMP/$ASSET"
  curl -fsSL "$BASE/$ASSET.sha256" -o "$TMP/$ASSET.sha256"
  EXPECTED="$(awk '{print $1}' "$TMP/$ASSET.sha256")"
  if command -v sha256sum >/dev/null 2>&1; then
    ACTUAL="$(sha256sum "$TMP/$ASSET" | awk '{print $1}')"
  elif command -v shasum >/dev/null 2>&1; then
    ACTUAL="$(shasum -a 256 "$TMP/$ASSET" | awk '{print $1}')"
  else
    echo "Cannot verify download: need sha256sum or shasum. Refusing to install unverified binary." >&2
    exit 1
  fi
  if [ -z "$EXPECTED" ] || [ "$EXPECTED" != "$ACTUAL" ]; then
    echo "Checksum mismatch for $ASSET — refusing to install." >&2
    echo "  expected: $EXPECTED" >&2
    echo "  actual:   $ACTUAL" >&2
    exit 1
  fi
  echo "Checksum verified: $ASSET"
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
