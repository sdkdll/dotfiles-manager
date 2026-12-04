# dotfiles-manager

Un **gestor de dotfiles multi-perfil** minúsculo y sin dependencias, escrito en Bash puro.
Ten varios conjuntos completos de dotfiles y cámbialos con un solo comando mediante
enlaces simbólicos.

```bash
dotfiles use trabajo
dotfiles use personal
dotfiles use -        # vuelve al perfil anterior
```

> ## ⚠️ Aviso de mantenimiento
>
> **No voy a actualizar tan seguido este proyecto, ya que no estoy tan enfocado en esto.**
> Funciona y es estable, pero no esperes respuestas rápidas a issues o PRs.
> Los forks, parches y pull requests son siempre bienvenidos.

---

## Características

- **Varios perfiles**: cada perfil replica `$HOME` completo.
- **Cambio instantáneo**: solo se sustituyen los enlaces; tus archivos viven en el repo.
- **Nunca se pierde nada**: lo que ya exista en el destino se mueve a un backup con fecha.
- **Enlaces por archivo o por directorio completo** (ideal para `~/.config/nvim`).
- **Patrones de exclusión** por perfil (cachés, archivos generados, secretos…).
- **Adopta tus dotfiles actuales** con `dotfiles add`, incluso si son symlinks externos.
- **Backups, undo y prune** incluidos.
- **Diagnóstico** con `dotfiles doctor`.
- **Bash 4+ puro**, sin dependencias (Git es opcional, solo para versionar el repo).
- **Autocompletado** de Bash incluido.

## Instalación

```bash
git clone https://github.com/sdkdll/dotfiles-manager.git
cd dotfiles-manager
./install.sh
```

Instala:

| Ruta | Qué |
| --- | --- |
| `~/.local/bin/dotfiles` | El comando |
| `~/.local/share/bash-completion/completions/dotfiles` | Autocompletado |

Puedes cambiar el destino con `BIN_DIR=/otra/ruta ./install.sh`, o desinstalar con
`./install.sh --uninstall`. Asegúrate de tener `~/.local/bin` en el `PATH`.

## Inicio rápido

```bash
dotfiles init --git                  # crea ~/dotfiles con el perfil "default"
dotfiles add .bashrc .config/nvim    # adopta tus dotfiles actuales
dotfiles status                      # ¿todo enlazado?

dotfiles new trabajo --from default  # clona el perfil
dotfiles use trabajo                 # cambia
dotfiles use -                       # vuelve
```

## Comandos

### Perfiles

| Comando | Descripción |
| --- | --- |
| `dotfiles list` | Lista los perfiles (`*` = activo) |
| `dotfiles current` | Muestra el perfil activo |
| `dotfiles use <perfil>` | Cambia de perfil (`use -` vuelve al anterior) |
| `dotfiles new <p> [--from <q>]` | Crea un perfil, opcionalmente clonado |
| `dotfiles delete <p> [-y]` | Borra un perfil (se mueve a backups) |
| `dotfiles diff <a> <b>` | Compara dos perfiles |

### Archivos

| Comando | Descripción |
| --- | --- |
| `dotfiles add <ruta>... [--into <p>]` | Adopta archivos/dirs en un perfil |
| `dotfiles add <dir> --split` | Adopta un directorio enlazando archivo por archivo |
| `dotfiles rm <ruta>... [-y]` | Deja de gestionar y devuelve el archivo a `$HOME` |
| `dotfiles status` | Comprueba los enlaces (ok / conflictos / faltantes) |
| `dotfiles link` | Re-crea y repara los enlaces del perfil activo |
| `dotfiles unlink` | Quita todos los enlaces (los archivos siguen en el repo) |
| `dotfiles edit [perfil]` | Abre el perfil en `$EDITOR` |

### Mantenimiento

| Comando | Descripción |
| --- | --- |
| `dotfiles doctor` | Diagnóstico completo: repo, git, enlaces, cobertura, backups |
| `dotfiles undo [-l] [backup] [-f]` | Restaura el último backup (o uno concreto) |
| `dotfiles prune [--days N] [-y]` | Borra backups con más de N días (30) |
| `dotfiles backups` | Lista los backups |

### Repositorio

| Comando | Descripción |
| --- | --- |
| `dotfiles init [perfil] [--git]` | Crea el repo y el primer perfil |
| `dotfiles git <args>` | Ejecuta git dentro del repo |
| `dotfiles self` | Guarda una copia del gestor en `tools/dotfiles` |

### Entorno

| Variable | Por defecto |
| --- | --- |
| `DOTFILES_HOME` | `~/dotfiles` |
| `XDG_STATE_HOME` | `~/.local/state` |
| `NO_COLOR` | sin definir (color activado) |

## Cómo funciona

```
~/dotfiles/
├── profiles/
│   ├── default/
│   │   ├── profile.conf   # descripción + patrones de exclusión
│   │   ├── dirs           # directorios enlazados completos
│   │   └── files/         # replica $HOME
│   └── trabajo/
│       └── ...
└── tools/dotfiles         # copia versionada opcional del script
```

- Cada entrada de `profiles/<p>/files/` se enlaza a la misma ruta relativa en `$HOME`.
- Los **archivos** se enlazan siempre uno a uno.
- Los **directorios** se recorren y se enlazan sus archivos, salvo que la ruta esté en
  `profiles/<p>/dirs`: entonces se enlaza el directorio completo (un solo enlace).
- `profile.conf` admite:

```ini
description = Portátil
exclude = .config/mi-app/cache/*
exclude = .local/share/*
```

- El estado (perfil activo, enlaces creados, backups) vive en
  `~/.local/state/dotfiles/`, fuera del repo.

## Seguridad

- Al activar un perfil, cualquier archivo real en el destino se **mueve a un backup**
  (`~/.local/state/dotfiles/backups/<fecha>/`); nunca se borra.
- `dotfiles use` solo elimina enlaces que apuntan al repo; no toca archivos ajenos.
- Al adoptar un symlink externo se copia el contenido real al repo y se deja de depender
  del origen.
- `dotfiles undo` restaura el backup más reciente (o el que elijas).

## Requisitos

- Bash 4 o superior
- Coreutils estándar (`find`, `readlink`, `sort`, `sed`, `awk`, `cp`, `mv`, `ln`)
- Git (opcional, recomendado)

## Tests

```bash
./tests/smoke.sh
```

Ejecuta todo el flujo en un `$HOME` temporal (init, add, cambio de perfil, conflicto,
undo, relink, borrado) y muestra los resultados.

## Licencia

[MIT](LICENSE) © 2026 sdkdll
