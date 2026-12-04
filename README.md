# dotfiles-manager

A tiny, dependency-free **multi-profile dotfiles manager** written in pure Bash.
Keep several complete sets of dotfiles and switch between them with one command,
using symlinks.

```bash
dotfiles use work
dotfiles use personal
dotfiles use -        # back to the previous profile
```

> ## ⚠️ Maintenance notice
>
> **I'm not going to update this project very often — it's not my main focus right now.**
> It works and is stable enough to use, but expect slow replies to issues and PRs.
> Forks, patches and pull requests are always welcome.

---

## Features

- **Multiple profiles**: each profile is a full tree that mirrors `$HOME`.
- **Instant switching**: only the symlinks are replaced; your files live in the repo.
- **Never lose data**: anything that already exists at the destination is moved to a
  timestamped backup before being replaced.
- **Per-file or whole-directory links**: files are linked individually; directories can be
  linked as a single unit (useful for `~/.config/nvim`).
- **Exclude patterns** per profile (caches, generated files, secrets…).
- **Adopt existing dotfiles** with `dotfiles add` — including symlinks that point elsewhere.
- **Backups, undo and prune** built in.
- **Diagnostics** with `dotfiles doctor`.
- **Pure Bash 4+**, no dependencies (Git is optional, only for versioning the repo).
- **Bash completion** included.

## Install

```bash
git clone https://github.com/sdkdll/dotfiles-manager.git
cd dotfiles-manager
./install.sh
```

This installs:

| Path | What |
| --- | --- |
| `~/.local/bin/dotfiles` | The command |
| `~/.local/share/bash-completion/completions/dotfiles` | Completion |

Use `BIN_DIR=/somewhere ./install.sh` to change the destination, or
`./install.sh --uninstall` to remove both files.

Make sure `~/.local/bin` is in your `PATH`.

## Quick start

```bash
dotfiles init --git                  # create ~/dotfiles with a "default" profile
dotfiles add .bashrc .config/nvim    # adopt your current dotfiles
dotfiles status                      # everything linked?

dotfiles new work --from default     # clone the profile
dotfiles use work                    # switch
dotfiles use -                       # back
```

## Commands

### Profiles

| Command | Description |
| --- | --- |
| `dotfiles list` | List profiles (`*` marks the active one) |
| `dotfiles current` | Print the active profile |
| `dotfiles use <profile>` | Switch to a profile (`use -` goes back) |
| `dotfiles new <p> [--from <q>]` | Create a profile, optionally cloned |
| `dotfiles delete <p> [-y]` | Delete a profile (moved to backups) |
| `dotfiles diff <a> <b>` | Compare two profiles |

### Files

| Command | Description |
| --- | --- |
| `dotfiles add <path>... [--into <p>]` | Adopt files/dirs into a profile |
| `dotfiles add <dir> --split` | Adopt a directory linking file by file |
| `dotfiles rm <path>... [-y]` | Stop managing and move the file back to `$HOME` |
| `dotfiles status` | Check links (ok / conflicts / missing) |
| `dotfiles link` | Re-create and repair links for the active profile |
| `dotfiles unlink` | Remove all managed links (files stay in the repo) |
| `dotfiles edit [profile]` | Open the profile directory in `$EDITOR` |

### Maintenance

| Command | Description |
| --- | --- |
| `dotfiles doctor` | Full diagnosis: repo, git, links, coverage, backups |
| `dotfiles undo [-l] [backup] [-f]` | Restore the last (or a given) backup |
| `dotfiles prune [--days N] [-y]` | Delete backups older than N days (30) |
| `dotfiles backups` | List backups |

### Repository

| Command | Description |
| --- | --- |
| `dotfiles init [profile] [--git]` | Create the repo and the first profile |
| `dotfiles git <args>` | Run git inside the repo |
| `dotfiles self` | Save a copy of the manager in `tools/dotfiles` |

### Environment

| Variable | Default |
| --- | --- |
| `DOTFILES_HOME` | `~/dotfiles` |
| `XDG_STATE_HOME` | `~/.local/state` |
| `NO_COLOR` | unset (colors on) |

## How it works

```
~/dotfiles/
├── profiles/
│   ├── default/
│   │   ├── profile.conf   # description + exclude patterns
│   │   ├── dirs           # directories linked as a whole
│   │   └── files/         # mirrors $HOME
│   └── work/
│       └── ...
└── tools/dotfiles         # optional versioned copy of the script
```

- Every entry in `profiles/<p>/files/` is symlinked to the same relative path in `$HOME`.
- **Files** are always linked one by one.
- **Directories** are traversed and their files linked, unless the relative path is listed
  in `profiles/<p>/dirs`; then the directory itself is symlinked (one link for the whole
  tree).
- `profile.conf` supports:

```ini
description = Laptop
exclude = .config/my-app/cache/*
exclude = .local/share/*
```

- State (active profile, created links, backups) lives in
  `~/.local/state/dotfiles/`, outside the repo.

## Safety

- When activating a profile, any real file found at a destination is **moved to a backup**
  (`~/.local/state/dotfiles/backups/<timestamp>/`), never deleted.
- `dotfiles use` only removes links that point into the repo; foreign files are untouched.
- Adopting an external symlink copies the real content into the repo, so it stops
  depending on the original location.
- `dotfiles undo` restores the most recent backup (or a chosen one).

## Requirements

- Bash 4 or newer
- Standard coreutils (`find`, `readlink`, `sort`, `sed`, `awk`, `cp`, `mv`, `ln`)
- Git (optional, recommended)

## Tests

```bash
./tests/smoke.sh
```

Runs the whole workflow in a temporary `$HOME` (init, add, switch, conflict, undo,
relink, delete) and reports pass/fail.

## License

[MIT](LICENSE) © 2026 sdkdll
