#!/usr/bin/env bash
# Double-click installer for the vtt-stdout single binary (Apple Silicon).
# No Python, no dependencies — this just clears the AirDrop quarantine flag and
# puts the `vtt-stdout` command on your PATH.
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BIN_SRC="$HERE/vtt-stdout"
BIN_DIR="$HOME/.local/bin"
BIN_DST="$BIN_DIR/vtt-stdout"

echo "==========================================="
echo "  Installing vtt-stdout"
echo "==========================================="

if [ "$(uname -m)" != "arm64" ]; then
  echo "ERROR: This binary needs an Apple Silicon Mac (M1/M2/M3/M4)." >&2
  echo "Detected: $(uname -m)." >&2
  read -r -p "Press Return to close." _ ; exit 1
fi

if [ ! -f "$BIN_SRC" ]; then
  echo "ERROR: vtt-stdout binary not found next to this installer." >&2
  read -r -p "Press Return to close." _ ; exit 1
fi

echo "==> Installing to $BIN_DST"
mkdir -p "$BIN_DIR"
cp "$BIN_SRC" "$BIN_DST"
chmod +x "$BIN_DST"

# AirDrop marks downloads as quarantined; clear it so macOS will run the binary.
xattr -dr com.apple.quarantine "$BIN_DST" 2>/dev/null || true

# Ensure ~/.local/bin is on PATH for future terminals.
if ! echo ":$PATH:" | grep -q ":$BIN_DIR:"; then
  PROFILE="$HOME/.zshrc"
  if ! grep -qs 'vtt-stdout PATH' "$PROFILE" 2>/dev/null; then
    {
      echo ''
      echo '# vtt-stdout PATH'
      echo 'export PATH="$HOME/.local/bin:$PATH"'
    } >> "$PROFILE"
    echo "==> Added ~/.local/bin to PATH in $PROFILE"
  fi
fi

echo
echo "==========================================="
echo "  Installed. Open a NEW Terminal window and run:"
echo
echo "      vtt-stdout"
echo
echo "  Capture to a file:   vtt-stdout >> ~/Desktop/session.txt"
echo "  Transcribe a file:   vtt-stdout --file recording.wav"
echo
echo "  macOS will ask for Microphone permission the first time — click Allow."
echo "  The first run unpacks the speech model once (a few seconds)."
echo "==========================================="
read -r -p "Done. Press Return to close." _
