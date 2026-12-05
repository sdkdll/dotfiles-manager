# bash completion para dotfiles
_dotfiles() {
  local cur prev words cword
  _init_completion 2>/dev/null || {
    COMPREPLY=()
    cur="${COMP_WORDS[COMP_CWORD]}"
    prev="${COMP_WORDS[COMP_CWORD-1]}"
  }

  local cmds="gui init list ls current use switch new delete add adopt rm unmanage status st link relink unlink diff edit backups doctor check undo restore prune clean self git version help"
  local repo="${DOTFILES_HOME:-$HOME/dotfiles}"

  _dotfiles_profiles() {
    local p
    [ -d "$repo/profiles" ] || return 0
    for p in "$repo"/profiles/*/; do
      [ -d "$p/files" ] || continue
      p="${p%/}"; p="${p##*/}"
      printf '%s\n' "$p"
    done
  }

  if [ "$COMP_CWORD" -eq 1 ]; then
    COMPREPLY=( $(compgen -W "$cmds" -- "$cur") )
    return 0
  fi

  case "${COMP_WORDS[1]}" in
    use|switch|delete|edit)
      COMPREPLY=( $(compgen -W "$(_dotfiles_profiles) -" -- "$cur") ) ;;
    new)
      if [ "$prev" = "--from" ]; then
        COMPREPLY=( $(compgen -W "$(_dotfiles_profiles)" -- "$cur") )
      else
        COMPREPLY=( $(compgen -W "--from" -- "$cur") )
      fi ;;
    diff)
      COMPREPLY=( $(compgen -W "$(_dotfiles_profiles)" -- "$cur") ) ;;
    add|adopt|rm|unmanage)
      [ "$prev" = "--into" ] && { COMPREPLY=( $(compgen -W "$(_dotfiles_profiles)" -- "$cur") ); return 0; }
      COMPREPLY=( $(compgen -f -- "$cur") $(compgen -W "--into --split" -- "$cur") ) ;;
    undo|restore)
      COMPREPLY=( $(compgen -W "-l --list -f --force" -- "$cur") ) ;;
    prune|clean)
      COMPREPLY=( $(compgen -W "--days -y --yes" -- "$cur") ) ;;
    git)
      COMPREPLY=( $(compgen -W "add commit push pull status log diff checkout branch stash" -- "$cur") ) ;;
  esac
  return 0
}
complete -o bashdefault -o default -F _dotfiles dotfiles
