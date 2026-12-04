#!/usr/bin/env bash
# Pruebas de humo: ejecuta todo el flujo en un $HOME temporal.
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DF="$ROOT/dotfiles"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

export HOME="$TMP/home"
export XDG_STATE_HOME="$TMP/state"
export NO_COLOR=1
mkdir -p "$HOME/.config/nvim" "$HOME/.config/kitty"

printf 'bashrc\n'  > "$HOME/.bashrc"
printf 'init\n'    > "$HOME/.config/nvim/init.lua"
printf 'kitty\n'   > "$HOME/.config/kitty/kitty.conf"

pass=0
fail=0
check() {
  if eval "$2"; then
    printf 'ok   %s\n' "$1"
    pass=$((pass + 1))
  else
    printf 'FAIL %s\n' "$1"
    fail=$((fail + 1))
  fi
}
run() { "$DF" "$@" >/dev/null 2>&1; }

# init + add
run init
check "init crea el perfil default"   '[ -d "$HOME/dotfiles/profiles/default/files" ]'
run add .bashrc .config/nvim
check "add enlaza el archivo"          '[ -L "$HOME/.bashrc" ]'
check "add conserva el contenido"      '[ "$(cat "$HOME/.bashrc")" = bashrc ]'
check "add enlaza el directorio"       '[ -L "$HOME/.config/nvim" ]'
check "status sin incidencias"         '"$DF" status | grep -q "0 incidencias"'

# perfiles
run new portatil --from default
check "new clona el perfil"            '[ -f "$HOME/dotfiles/profiles/portatil/files/.bashrc" ]'
run use portatil
check "use activa el perfil"           '[ "$("$DF" current)" = portatil ]'
run use -
check "use - vuelve al anterior"       '[ "$("$DF" current)" = default ]'
run diff default portatil
check "diff funciona"                  '"$DF" diff default portatil >/dev/null'

# conflicto + backup + undo
rm "$HOME/.bashrc"
printf 'manual\n' > "$HOME/.bashrc"
run use default
check "conflicto se respalda"          'ls "$XDG_STATE_HOME"/dotfiles/backups/*/.bashrc >/dev/null 2>&1'
run undo
check "undo restaura el original"      '[ "$(cat "$HOME/.bashrc")" = manual ]'

# reparar y diagnosticar
run link
check "link repara el enlace"          '[ -L "$HOME/.bashrc" ]'
run doctor
check "doctor sale con 0"              '"$DF" doctor >/dev/null'

# dejar de gestionar
run rm .config/nvim -y
check "rm devuelve el directorio"      '[ -f "$HOME/.config/nvim/init.lua" ] && [ ! -L "$HOME/.config/nvim" ]'
run add .config/nvim
check "add lo vuelve a enlazar"        '[ -L "$HOME/.config/nvim" ]'

# borrar perfil
run delete portatil -y
check "delete borra el perfil"         '[ ! -d "$HOME/dotfiles/profiles/portatil" ]'

printf '\n%d passed, %d failed\n' "$pass" "$fail"
[ "$fail" -eq 0 ]
