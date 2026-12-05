# dotfiles-manager

Un **gestor de dotfiles multi-perfil** con interfaz gráfica GTK4 / libadwaita,
escrito en Rust. Ten varios conjuntos completos de dotfiles y cámbialos con un
solo comando mediante enlaces simbólicos.

```bash
dotfiles use trabajo
dotfiles use personal
dotfiles use -        # vuelve al perfil anterior
dotfiles gui          # abre la interfaz gráfica
```

Mantiene el **mismo formato en disco y el mismo estado** que la versión original
en Bash puro (`profiles/<perfil>/profile.conf`, `profiles/<perfil>/dirs`,
`profiles/<perfil>/files/…` y `~/.local/state/dotfiles`), así que los perfiles
existentes siguen funcionando sin migración.

> [!WARNING]
> Vibe Coded Project: This is a fully vibe-coded project. If you are uncomfortable with this, please feel free to ignore this repository.

> **Proyecto secundario, sin mantenimiento activo.** Funciona y es lo bastante
> estable para usarlo, pero las respuestas a issues y PRs pueden tardar. Los
> forks y parches son bienvenidos.

---

## Características

- **Perfiles** como árboles completos que replican `$HOME`; cambiar de perfil es
  un solo comando.
- **Interfaz gráfica** (GTK4 + libadwaita): perfiles, estado de los enlaces,
  archivos gestionados, backups y diagnóstico, con botones para lo habitual.
- **Enlaces por archivo o de directorio completo**: por defecto los directorios
  se expanden archivo a archivo; si aparecen en `dirs`, se enlaza el directorio
  entero.
- **Conflictos seguros**: los archivos reales que ya existen se mueven a un
  backup con fecha en lugar de sobrescribirse.
- **Exclusiones glob** por perfil (`profile.conf`).
- **Mantenimiento**: `doctor`, `undo`, `prune`, `diff` e integración con Git.

## Requisitos

- Rust (edición 2021; probado con 1.100)
- GTK4 y libadwaita (cabeceras de desarrollo)

En Arch Linux:

```bash
sudo pacman -S rust gtk4 libadwaita
```

En Debian/Ubuntu los paquetes son `rustc cargo libgtk-4-dev libadwaita-1-dev`.

## Instalación

```bash
git clone https://github.com/sdkdll/dotfiles-manager.git ~/dotfiles
cd ~/dotfiles
./install.sh
```

`install.sh` compila en modo release e instala:

- `~/.local/bin/dotfiles`
- `~/.local/share/applications/io.github.chajuu.Dotfiles.desktop`
- `~/.local/share/bash-completion/completions/dotfiles`

Usa `./install.sh --uninstall` para quitar el binario y la entrada de menú.
También puedes compilar a mano:

```bash
cargo build --release
install -Dm755 target/release/dotfiles ~/.local/bin/dotfiles
```

## Inicio rápido

```bash
# Inicializa el repo y el primer perfil (por defecto ~/dotfiles)
dotfiles init --git

# Adopta archivos y directorios en el perfil activo
dotfiles add .bashrc .config/nvim

# Comprueba que todo está enlazado
dotfiles status

# Abre la interfaz gráfica
dotfiles gui

# Crea una variante y cámbiate a ella
dotfiles new portatil --from default
dotfiles use portatil
dotfiles use -            # vuelve a default

# Versiona tus dotfiles
dotfiles git add -A
dotfiles git commit -m "perfil portatil"
```

## Cómo funciona

```
dotfiles/
├── profiles/
│   └── <perfil>/
│       ├── profile.conf   # descripción y exclusiones
│       ├── dirs           # directorios enlazados completos
│       └── files/         # árbol que replica $HOME
└── .git/                  # opcional: historial de tus dotfiles
```

- Cada archivo de `profiles/<perfil>/files/` se enlaza en la misma ruta relativa
  dentro de `$HOME`.
- Los directorios se recorren y se enlazan sus archivos **salvo** que estén
  listados en `profiles/<perfil>/dirs`; entonces se enlaza el directorio entero.
- `profile.conf` admite:

```ini
description = Portátil
exclude = .config/mi-app/cache/*
exclude = .local/share/*
```

## Comandos

| Comando | Descripción |
| --- | --- |
| `dotfiles gui` | Abre la interfaz GTK4 |
| `dotfiles list` | Lista los perfiles (el activo con `*`) |
| `dotfiles current` | Muestra el perfil activo |
| `dotfiles use <p>` | Cambia al perfil `<p>` (`use -` vuelve) |
| `dotfiles new <p> [--from <q>]` | Crea un perfil, opcionalmente clonado |
| `dotfiles delete <p> [-y]` | Borra un perfil (se mueve a backups) |
| `dotfiles diff <a> <b>` | Compara dos perfiles |
| `dotfiles add <ruta>...` | Adopta archivos/dirs en el perfil activo |
| `dotfiles add <dir> --split` | Adopta un directorio archivo por archivo |
| `dotfiles add <ruta> --into <p>` | Adopta en un perfil concreto |
| `dotfiles rm <ruta>...` | Deja de gestionar y devuelve el archivo |
| `dotfiles status` | Comprueba enlaces (ok / conflictos / faltantes) |
| `dotfiles link` | Re-crea/repara los enlaces del perfil activo |
| `dotfiles unlink` | Quita todos los enlaces (conserva el repo) |
| `dotfiles edit [p]` | Abre un perfil en `$EDITOR` |
| `dotfiles doctor` | Diagnóstico de repo, enlaces y estado |
| `dotfiles undo [-l] [b]` | Restaura el último backup (o el indicado) |
| `dotfiles prune [--days N]` | Borra backups con más de N días (30 por defecto) |
| `dotfiles backups` | Lista las copias de seguridad |
| `dotfiles init [p] [--git]` | Crea el repo y el perfil inicial |
| `dotfiles git <args>` | Ejecuta Git dentro del repo |
| `dotfiles self` | Explica dónde vive el código del gestor |

## Estado y backups

El gestor guarda su estado en `${XDG_STATE_HOME:-~/.local/state}/dotfiles`:
`active`, `previous`, `links` y `dirs`. Los conflictos se respaldan en
`backups/<fecha>/` y los perfiles borrados en `backups/deleted-<fecha>/`.

- `dotfiles use` solo elimina enlaces que apuntan al repo; nunca toca archivos
  ajenos.
- Al adoptar un enlace simbólico externo, su contenido real se copia al repo.

## Migrar desde v1 (Bash)

v2 lee los mismos perfiles y el mismo estado que v1, así que puedes reemplazar
el binario y seguir con tu configuración. Para volver atrás, la implementación
v1 está en la etiqueta `v1.1.0`:

```bash
git checkout v1.1.0
install -Dm755 dotfiles ~/.local/bin/dotfiles
```

## Licencia

MIT — ver [LICENSE](LICENSE).
