#!/usr/bin/env bash
# Instalador de dotfiles-manager (Rust + GTK4). No usa sudo.
set -euo pipefail

SRC="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BIN_DIR="${BIN_DIR:-$HOME/.local/bin}"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}"
DESKTOP="$DATA_DIR/applications/io.github.chajuu.Dotfiles.desktop"
COMPLETION="$DATA_DIR/bash-completion/completions/dotfiles"

if [ "${1:-}" = "--uninstall" ]; then
  rm -f "$BIN_DIR/dotfiles" "$DESKTOP" "$COMPLETION"
  command -v update-desktop-database >/dev/null 2>&1 &&
    update-desktop-database "$DATA_DIR/applications" 2>/dev/null || true
  echo "dotfiles desinstalado de $BIN_DIR y $DATA_DIR"
  exit 0
fi

if ! command -v cargo >/dev/null 2>&1; then
  echo "error: falta cargo. Instala Rust (p. ej. 'sudo pacman -S rust')." >&2
  exit 1
fi

echo "Compilando dotfiles-manager…"
cargo build --release --manifest-path "$SRC/Cargo.toml"

install -Dm755 "$SRC/target/release/dotfiles" "$BIN_DIR/dotfiles"
install -Dm644 "$SRC/packaging/io.github.chajuu.Dotfiles.desktop" "$DESKTOP"
install -Dm644 "$SRC/completions/dotfiles.bash" "$COMPLETION"
command -v update-desktop-database >/dev/null 2>&1 &&
  update-desktop-database "$DATA_DIR/applications" 2>/dev/null || true

echo "Instalado:"
echo "  $BIN_DIR/dotfiles"
echo "  $DESKTOP"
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
echo "O abre la interfaz con: dotfiles gui"
