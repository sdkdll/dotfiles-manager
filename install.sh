#!/usr/bin/env bash
# Instalador de dotfiles-manager (sin sudo).
set -euo pipefail

SRC="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BIN_DIR="${BIN_DIR:-$HOME/.local/bin}"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}"
COMPLETION="$DATA_DIR/bash-completion/completions/dotfiles"

if [ "${1:-}" = "--uninstall" ]; then
  rm -f "$BIN_DIR/dotfiles" "$COMPLETION"
  echo "dotfiles desinstalado de $BIN_DIR y $COMPLETION"
  exit 0
fi

install -Dm755 "$SRC/dotfiles" "$BIN_DIR/dotfiles"
install -Dm644 "$SRC/completions/dotfiles.bash" "$COMPLETION"

echo "Instalado:"
echo "  $BIN_DIR/dotfiles"
echo "  $COMPLETION"

case ":$PATH:" in
  *":$BIN_DIR:"*) ;;
  *)
    echo
    echo "Aviso: $BIN_DIR no está en tu PATH. Añade esto a tu shell rc:"
    echo "  export PATH=\"$BIN_DIR:\$PATH\""
    ;;
esac

echo
"$BIN_DIR/dotfiles" version
echo "Empieza con: dotfiles init --git"
