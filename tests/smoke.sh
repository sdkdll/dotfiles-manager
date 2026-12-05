#!/usr/bin/env bash
# Pruebas de humo: ejecuta el flujo completo en un $HOME temporal.
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DF="${DF:-$ROOT/target/debug/dotfiles}"

if [ ! -x "$DF" ]; then
  echo "Compilando $DF…"
  cargo build --manifest-path "$ROOT/Cargo.toml" || exit 1
fi

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

export HOME="$TMP/home"
export XDG_STATE_HOME="$TMP/state"
export NO_COLOR=1
export GIT_CONFIG_GLOBAL=/dev/null
export GIT_AUTHOR_NAME=test GIT_AUTHOR_EMAIL=test@example.com
export GIT_COMMITTER_NAME=test GIT_COMMITTER_EMAIL=test@example.com
mkdir -p "$HOME/.config/nvim" "$HOME/.config/kitty" "$HOME/.config/split"

printf 'bashrc\n' > "$HOME/.bashrc"
printf 'init\n'   > "$HOME/.config/nvim/init.lua"
printf 'kitty\n'  > "$HOME/.config/kitty/kitty.conf"
printf 'a\n'      > "$HOME/.config/split/a.conf"
printf 'b\n'      > "$HOME/.config/split/b.conf"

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
run init --git
check "init crea el perfil default"    '[ -d "$HOME/dotfiles/profiles/default/files" ]'
check "init crea profile.conf"         '[ -f "$HOME/dotfiles/profiles/default/profile.conf" ]'
check "init crea el repo git"          '[ -d "$HOME/dotfiles/.git" ]'

run add .bashrc .config/nvim
check "add enlaza el archivo"          '[ -L "$HOME/.bashrc" ]'
check "add conserva el contenido"      '[ "$(cat "$HOME/.bashrc")" = bashrc ]'
check "add enlaza el directorio"       '[ -L "$HOME/.config/nvim" ]'
check "status sin incidencias"         '"$DF" status | grep -q "0 incidencias"'

run add --split .config/split
check "split enlaza archivo por archivo" '[ -L "$HOME/.config/split/a.conf" ] && [ ! -L "$HOME/.config/split" ]'
check "split conserva el contenido"      '[ "$(cat "$HOME/.config/split/b.conf")" = b ]'

# perfiles
check "list marca el activo"           '"$DF" list | grep -q "\* default"'
run new copia --from default
check "new crea el perfil copia"       '[ -d "$HOME/dotfiles/profiles/copia/files" ]'
check "diff sin diferencias"           '[ -z "$("$DF" diff default copia 2>/dev/null)" ]'
run use copia
check "use cambia el activo"           '[ "$("$DF" current)" = copia ]'
run use -
check "use - vuelve al anterior"       '[ "$("$DF" current)" = default ]'

# rm devuelve el archivo
run rm .bashrc -y
check "rm quita el enlace"             '[ ! -L "$HOME/.bashrc" ]'
check "rm devuelve el contenido"       '[ "$(cat "$HOME/.bashrc")" = bashrc ]'

# reparar enlaces
run add .bashrc
run unlink -y
check "unlink deja incidencias"        '! "$DF" status | grep -q "0 incidencias"'
run link
check "link repara los enlaces"        '"$DF" status | grep -q "0 incidencias"'

# doctor (todo correcto antes de provocar conflictos)
check "doctor sin errores"             '"$DF" doctor | grep -q "Todo correcto"'

# conflicto -> backup -> undo
rm "$HOME/.bashrc"
printf 'local\n' > "$HOME/.bashrc"
run use default
check "use respalda el conflicto"      '[ -L "$HOME/.bashrc" ]'
check "el backup existe"               'ls "$XDG_STATE_HOME/dotfiles/backups"/*/.bashrc >/dev/null 2>&1'
check "undo -l lista el backup"        '"$DF" undo -l | grep -q "^  [0-9]"'
run undo
check "undo restaura el archivo real"  '[ ! -L "$HOME/.bashrc" ] && [ "$(cat "$HOME/.bashrc")" = local ]'

# borrar y recuperar un perfil
run delete copia -y
check "delete quita el perfil"         '[ ! -d "$HOME/dotfiles/profiles/copia" ]'
DEL="$(find "$XDG_STATE_HOME/dotfiles/backups" -maxdepth 1 -type d -name "deleted-*" | head -1)"
check "delete mueve el perfil a backups" '[ -n "$DEL" ]'
run undo "$(basename "$DEL")"
check "undo recupera el perfil borrado" '[ -d "$HOME/dotfiles/profiles/copia/files" ]'

# prune
mkdir -p "$XDG_STATE_HOME/dotfiles/backups/viejo"
touch -d '40 days ago' "$XDG_STATE_HOME/dotfiles/backups/viejo"
run prune --days 30 -y
check "prune borra backups antiguos"   '[ ! -d "$XDG_STATE_HOME/dotfiles/backups/viejo" ]'

printf '\n%d ok, %d fallo(s)\n' "$pass" "$fail"
[ "$fail" -eq 0 ]
