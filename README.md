# dotfiles-manager

A **multi-profile dotfiles manager** with a GTK4 / libadwaita desktop interface,
written in Rust. Keep several complete sets of dotfiles and switch between them
with one command, using symlinks.

```bash
dotfiles use work
dotfiles use personal
dotfiles use -        # back to the previous profile
dotfiles gui          # open the graphical interface
```

It keeps the **same on-disk format and state** as the original pure-Bash version
(`profiles/<name>/profile.conf`, `profiles/<name>/dirs`,
`profiles/<name>/files/…` and `~/.local/state/dotfiles`), so existing setups keep
working without migration.

> [!WARNING]
> **Vibe Coded Project:** This is a fully vibe-coded project. If you are uncomfortable with this, please feel free to ignore this repository.

> **Side project, not actively maintained.** It works and is stable enough to
> use, but expect slow replies to issues and pull requests. Forks and patches
> are always welcome.

---

## Features

- **Profiles** are complete trees mirroring `$HOME`; switching is one command.
- **GUI** (GTK4 + libadwaita): profiles, link status, managed files, backups and
  diagnostics, with buttons for the common operations.
- **Per-file or whole-directory links**: directories are expanded file by file
  by default; list a directory in `dirs` to link it as a whole.
- **Safe conflicts**: real files found at a destination are moved to a timestamped
  backup instead of being overwritten.
- **Glob exclusions** per profile (`profile.conf`).
- **Maintenance**: `doctor`, `undo`, `prune`, `diff`, and Git integration.

## Requirements

- Rust (edition 2021; tested with 1.100)
- GTK4 and libadwaita development files

On Arch Linux:

```bash
sudo pacman -S rust gtk4 libadwaita
```

On Debian/Ubuntu the packages are `rustc cargo libgtk-4-dev libadwaita-1-dev`.

## Install

```bash
git clone https://github.com/sdkdll/dotfiles-manager.git ~/dotfiles
cd ~/dotfiles
./install.sh
```

`install.sh` builds in release mode and installs:

- `~/.local/bin/dotfiles`
- `~/.local/share/applications/io.github.chajuu.Dotfiles.desktop`
- `~/.local/share/bash-completion/completions/dotfiles`

Use `./install.sh --uninstall` to remove the binary and the desktop entry.
You can also build manually:

```bash
cargo build --release
install -Dm755 target/release/dotfiles ~/.local/bin/dotfiles
```

## Quick start

```bash
# Initialize the repo and the first profile (defaults to ~/dotfiles)
dotfiles init --git

# Adopt files and directories into the active profile
dotfiles add .bashrc .config/nvim

# Check that every entry is linked correctly
dotfiles status

# Open the graphical interface
dotfiles gui

# Create a variant and switch to it
dotfiles new laptop --from default
dotfiles use laptop
dotfiles use -            # back to default

# Version your dotfiles
dotfiles git add -A
dotfiles git commit -m "laptop profile"
```

## How it works

```
dotfiles/
├── profiles/
│   └── <profile>/
│       ├── profile.conf   # description and exclusions
│       ├── dirs           # directories linked as a whole
│       └── files/         # tree mirroring $HOME
└── .git/                  # optional: your dotfiles history
```

- Every file under `profiles/<profile>/files/` is symlinked at the same relative
  path inside `$HOME`.
- Directories are traversed and their files linked individually, **unless** the
  directory is listed in `profiles/<profile>/dirs`; then the directory itself is
  linked.
- `profile.conf` supports:

```ini
description = Laptop
exclude = .config/my-app/cache/*
exclude = .local/share/*
```

## Commands

| Command | Description |
| --- | --- |
| `dotfiles gui` | Open the GTK4 interface |
| `dotfiles list` | List profiles (active marked with `*`) |
| `dotfiles current` | Print the active profile |
| `dotfiles use <p>` | Switch to profile `<p>` (`use -` goes back) |
| `dotfiles new <p> [--from <q>]` | Create a profile, optionally cloned |
| `dotfiles delete <p> [-y]` | Delete a profile (moved to backups) |
| `dotfiles diff <a> <b>` | Compare two profiles |
| `dotfiles add <path>...` | Adopt files/directories into the active profile |
| `dotfiles add <dir> --split` | Adopt a directory file by file |
| `dotfiles add <path> --into <p>` | Adopt into a specific profile |
| `dotfiles rm <path>...` | Stop managing and return the file to `$HOME` |
| `dotfiles status` | Check links (ok / conflicts / missing) |
| `dotfiles link` | Re-create/repair the active profile links |
| `dotfiles unlink` | Remove all managed links (keeps the repo) |
| `dotfiles edit [p]` | Open a profile in `$EDITOR` |
| `dotfiles doctor` | Diagnose repo, links and state |
| `dotfiles undo [-l] [b]` | Restore the latest (or a given) backup |
| `dotfiles prune [--days N]` | Delete backups older than N days (30 by default) |
| `dotfiles backups` | List backups |
| `dotfiles init [p] [--git]` | Create the repo and the initial profile |
| `dotfiles git <args>` | Run Git inside the repo |
| `dotfiles self` | Explain where the manager source lives |

## State and backups

The manager stores its state in `${XDG_STATE_HOME:-~/.local/state}/dotfiles`:
`active`, `previous`, `links`, and `dirs`. Conflicts are backed up under
`backups/<timestamp>/`, and deleted profiles under
`backups/deleted-<timestamp>/`.

- `dotfiles use` only removes links that point into the repo; it never touches
  foreign files.
- When adopting an external symlink, its real content is copied into the repo.

## Migrating from v1 (Bash)

v2 reads the same profiles and state as v1, so you can replace the binary and
keep using your existing setup. If you want to go back, the v1 implementation
is available at tag `v1.1.0`:

```bash
git checkout v1.1.0
install -Dm755 dotfiles ~/.local/bin/dotfiles
```

## License

MIT — see [LICENSE](LICENSE).
