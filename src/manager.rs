//! Núcleo del gestor: perfiles, enlaces simbólicos, backups y diagnóstico.
//!
//! Mantiene el mismo formato en disco que el CLI original:
//!   <repo>/profiles/<perfil>/{profile.conf,dirs,files/...}
//!   ${XDG_STATE_HOME}/dotfiles/{active,previous,links,dirs,backups/...}

use anyhow::{bail, Context, Result};
use std::env;
use std::ffi::OsStr;
use std::fs;
use std::io::{self, IsTerminal, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

use crate::glob::glob_match;
use crate::model::*;
use crate::paths::Paths;

pub struct Manager {
    pub paths: Paths,
}

impl Manager {
    pub fn new() -> Self {
        Self {
            paths: Paths::discover(),
        }
    }

    // ------------------------------------------------------------ utilidades

    fn ensure_state(&self) -> Result<()> {
        fs::create_dir_all(&self.paths.state)
            .with_context(|| format!("no puedo crear {}", self.paths.state.display()))?;
        fs::create_dir_all(&self.paths.backup_root)
            .with_context(|| format!("no puedo crear {}", self.paths.backup_root.display()))?;
        Ok(())
    }

    fn need_repo(&self) -> Result<()> {
        if !self.paths.profiles.is_dir() {
            bail!(
                "no existe el repo '{}'. Ejecuta: dotfiles init",
                self.paths.repo.display()
            );
        }
        Ok(())
    }

    pub fn valid_name(name: &str) -> bool {
        !name.is_empty()
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    }

    pub fn profile_exists(&self, name: &str) -> bool {
        self.paths.profile_files(name).is_dir()
    }

    pub fn active_profile(&self) -> Option<String> {
        let s = fs::read_to_string(&self.paths.active_file).ok()?;
        let s = s.trim();
        if s.is_empty() {
            None
        } else {
            Some(s.to_string())
        }
    }

    pub fn previous_profile(&self) -> Option<String> {
        let s = fs::read_to_string(&self.paths.prev_file).ok()?;
        let s = s.trim();
        if s.is_empty() {
            None
        } else {
            Some(s.to_string())
        }
    }

    fn read_lines(path: &Path) -> Vec<String> {
        fs::read_to_string(path)
            .map(|s| {
                s.lines()
                    .filter(|l| !l.is_empty())
                    .map(|l| l.to_string())
                    .collect()
            })
            .unwrap_or_default()
    }

    fn write_lines(path: &Path, lines: &[String]) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut out = String::new();
        for l in lines {
            out.push_str(l);
            out.push('\n');
        }
        fs::write(path, out).with_context(|| format!("no puedo escribir {}", path.display()))?;
        Ok(())
    }

    fn record_link(&self, dest: &Path) -> Result<()> {
        let mut lines = Self::read_lines(&self.paths.links_file);
        let s = dest.to_string_lossy().to_string();
        if !lines.iter().any(|l| l == &s) {
            lines.push(s);
            Self::write_lines(&self.paths.links_file, &lines)?;
        }
        Ok(())
    }

    fn record_dir(&self, dir: &Path) -> Result<()> {
        if dir == self.paths.home || dir == Path::new("/") {
            return Ok(());
        }
        let mut lines = Self::read_lines(&self.paths.dirs_file);
        let s = dir.to_string_lossy().to_string();
        if !lines.iter().any(|l| l == &s) {
            lines.push(s);
            Self::write_lines(&self.paths.dirs_file, &lines)?;
        }
        Ok(())
    }

    fn exists_or_link(path: &Path) -> bool {
        fs::symlink_metadata(path).is_ok()
    }

    fn is_symlink(path: &Path) -> bool {
        fs::symlink_metadata(path)
            .map(|m| m.file_type().is_symlink())
            .unwrap_or(false)
    }

    fn is_dir_no_link(path: &Path) -> bool {
        fs::symlink_metadata(path)
            .map(|m| m.file_type().is_dir())
            .unwrap_or(false)
    }

    /// `readlink -f` aproximado: resuelve si puede; si no, deja la ruta tal cual.
    fn resolve(path: &Path) -> PathBuf {
        fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
    }

    fn is_ours(&self, link: &Path) -> bool {
        if !Self::is_symlink(link) {
            return false;
        }
        let Ok(target) = fs::read_link(link) else {
            return false;
        };
        let repo = self.paths.repo.to_string_lossy();
        let prefix = format!("{}/", repo.trim_end_matches('/'));
        target.to_string_lossy().starts_with(&prefix)
    }

    fn backup_path(&self, dest: &Path) -> Result<Vec<String>> {
        let mut logs = Vec::new();
        if !Self::exists_or_link(dest) {
            return Ok(logs);
        }
        let rel = dest.strip_prefix(&self.paths.home).unwrap_or(dest);
        let out = self.paths.backup_root.join(Paths::stamp()).join(rel);
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("no puedo crear {}", parent.display()))?;
        }
        fs::rename(dest, &out)
            .with_context(|| format!("no puedo mover {} a {}", dest.display(), out.display()))?;
        logs.push(format!(
            "aviso: conflicto: {} respaldado en {}",
            dest.display(),
            out.display()
        ));
        Ok(logs)
    }

    fn make_parent(&self, dest: &Path) -> Result<()> {
        let mut d = dest.parent().map(Path::to_path_buf);
        while let Some(dir) = d {
            if dir == self.paths.home || dir == Path::new("/") || dir.is_dir() {
                break;
            }
            self.record_dir(&dir)?;
            d = dir.parent().map(Path::to_path_buf);
        }
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("no puedo crear {}", parent.display()))?;
        }
        Ok(())
    }

    fn link_item(&self, src: &Path, dest: &Path) -> Result<Vec<String>> {
        let mut logs = Vec::new();
        if Self::is_symlink(dest) {
            let want = Self::resolve(src);
            let got = Self::resolve(dest);
            if got == want {
                self.record_link(dest)?;
                return Ok(logs);
            }
            if !self.is_ours(dest) {
                logs.extend(self.backup_path(dest)?);
            }
            if Self::is_symlink(dest) {
                fs::remove_file(dest)
                    .with_context(|| format!("no puedo borrar {}", dest.display()))?;
            }
        } else if Self::exists_or_link(dest) {
            logs.extend(self.backup_path(dest)?);
        }
        self.make_parent(dest)?;
        symlink(src, dest).with_context(|| format!("no puedo enlazar {}", dest.display()))?;
        self.record_link(dest)?;
        Ok(logs)
    }

    fn is_excluded(&self, profile: &str, rel: &str) -> bool {
        for pat in self.excludes(profile) {
            if glob_match(&pat, rel) {
                return true;
            }
        }
        false
    }

    fn excludes(&self, profile: &str) -> Vec<String> {
        let path = self.paths.profile_conf(profile);
        let Ok(text) = fs::read_to_string(path) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("exclude") {
                let rest = rest.trim_start();
                if let Some(v) = rest.strip_prefix('=') {
                    out.push(v.trim_start().to_string());
                }
            }
        }
        out
    }

    fn is_whole_dir(&self, profile: &str, rel: &str) -> bool {
        Self::read_lines(&self.paths.whole_dirs_file(profile))
            .iter()
            .any(|l| l == rel)
    }

    fn set_whole_dir(&self, profile: &str, rel: &str) -> Result<()> {
        let mut lines = Self::read_lines(&self.paths.whole_dirs_file(profile));
        if !lines.iter().any(|l| l == rel) {
            lines.push(rel.to_string());
            Self::write_lines(&self.paths.whole_dirs_file(profile), &lines)?;
        }
        Ok(())
    }

    fn unset_whole_dir(&self, profile: &str, rel: &str) -> Result<()> {
        let mut lines = Self::read_lines(&self.paths.whole_dirs_file(profile));
        lines.retain(|l| l != rel);
        Self::write_lines(&self.paths.whole_dirs_file(profile), &lines)?;
        Ok(())
    }

    fn sorted_entries(dir: &Path) -> Result<Vec<fs::DirEntry>> {
        let mut entries: Vec<_> = fs::read_dir(dir)
            .with_context(|| format!("no puedo leer {}", dir.display()))?
            .filter_map(|e| e.ok())
            .collect();
        entries.sort_by(|a, b| a.file_name().as_bytes().cmp(b.file_name().as_bytes()));
        Ok(entries)
    }

    pub fn profile_desc(&self, profile: &str) -> String {
        let Ok(text) = fs::read_to_string(self.paths.profile_conf(profile)) else {
            return String::new();
        };
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("description") {
                let rest = rest.trim_start();
                if let Some(v) = rest.strip_prefix('=') {
                    return v.trim_start().to_string();
                }
            }
        }
        String::new()
    }

    fn link_tree(&self, profile: &str, dir: &Path, base: &str) -> Result<Vec<String>> {
        let mut logs = Vec::new();
        for entry in Self::sorted_entries(dir)? {
            let name = entry.file_name().to_string_lossy().to_string();
            let rel = if base.is_empty() {
                name.clone()
            } else {
                format!("{base}/{name}")
            };
            if self.is_excluded(profile, &rel) {
                logs.push(format!("  excluido: {rel}"));
                continue;
            }
            let is_dir = entry
                .file_type()
                .map(|t| t.is_dir())
                .unwrap_or(false);
            if is_dir && !self.is_whole_dir(profile, &rel) {
                logs.extend(self.link_tree(profile, &entry.path(), &rel)?);
            } else {
                logs.extend(self.link_item(&entry.path(), &self.paths.home.join(&rel))?);
            }
        }
        Ok(logs)
    }

    fn link_profile(&self, profile: &str) -> Result<Vec<String>> {
        let files = self.paths.profile_files(profile);
        if !files.is_dir() {
            return Ok(Vec::new());
        }
        self.link_tree(profile, &files, "")
    }

    fn unlink_all(&self) -> Result<Vec<String>> {
        let mut logs = Vec::new();
        let links = Self::read_lines(&self.paths.links_file);
        let mut kept: Vec<String> = Vec::new();
        for d in &links {
            let path = PathBuf::from(d);
            if self.is_ours(&path) {
                if let Err(e) = fs::remove_file(&path) {
                    logs.push(format!("aviso: no puedo borrar {}: {e}", path.display()));
                }
            } else if Self::exists_or_link(&path) {
                logs.push(format!(
                    "aviso: no toco {} (no es un enlace del gestor)",
                    path.display()
                ));
                kept.push(d.clone());
            }
        }
        Self::write_lines(&self.paths.links_file, &kept)?;

        let mut dirs = Self::read_lines(&self.paths.dirs_file);
        dirs.sort_by_key(|d| std::cmp::Reverse(d.len()));
        for d in &dirs {
            let _ = fs::remove_dir(d);
        }
        Self::write_lines(&self.paths.dirs_file, &[])?;
        Ok(logs)
    }

    fn count_tree(&self, profile: &str, dir: &Path, base: &str) -> usize {
        let mut n = 0;
        let Ok(entries) = Self::sorted_entries(dir) else {
            return 0;
        };
        for entry in entries {
            let name = entry.file_name().to_string_lossy().to_string();
            let rel = if base.is_empty() {
                name
            } else {
                format!("{base}/{name}")
            };
            if self.is_excluded(profile, &rel) {
                continue;
            }
            let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
            if is_dir && !self.is_whole_dir(profile, &rel) {
                n += self.count_tree(profile, &entry.path(), &rel);
            } else {
                n += 1;
            }
        }
        n
    }

    // ---------------------------------------------------------------- perfiles

    pub fn list(&self) -> Result<Vec<Profile>> {
        self.need_repo()?;
        let active = self.active_profile();
        let mut out = Vec::new();
        for entry in Self::sorted_entries(&self.paths.profiles)? {
            let files = entry.path().join("files");
            if !files.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            let entries = self.count_tree(&name, &files, "");
            out.push(Profile {
                description: self.profile_desc(&name),
                active: active.as_deref() == Some(name.as_str()),
                whole_dirs: Self::read_lines(&self.paths.whole_dirs_file(&name)),
                name,
                entries,
            });
        }
        Ok(out)
    }

    pub fn init(&self, name: &str, git: bool) -> Result<Vec<String>> {
        if !Self::valid_name(name) {
            bail!("nombre de perfil inválido: {name}");
        }
        fs::create_dir_all(self.paths.profile_files(name))
            .with_context(|| format!("no puedo crear {}", self.paths.profiles.display()))?;
        self.ensure_state()?;

        let conf = self.paths.profile_conf(name);
        if !conf.exists() {
            fs::write(
                &conf,
                "# Configuración del perfil\ndescription = Perfil principal\n\n\
                 # Patrones (glob, relativos a $HOME) que NO se enlazan.\n\
                 # exclude = .config/mi-app/cache/*\n\
                 # exclude = .local/share/*\n",
            )?;
        }

        let readme = self.paths.repo.join("README.md");
        if !readme.exists() {
            fs::write(
                &readme,
                "# Mis dotfiles\n\nGestionados con `dotfiles`. Cada perfil es un árbol que replica `$HOME`:\n\n\
                 ```\nprofiles/<perfil>/profile.conf   # descripción y exclusiones\n\
                 profiles/<perfil>/files/...      # archivos enlazados dentro de $HOME\n```\n\n\
                 Comandos:\n\n| Comando | Descripción |\n| --- | --- |\n\
                 | `dotfiles list` | Ver perfiles |\n| `dotfiles use <perfil>` | Cambiar de perfil |\n\
                 | `dotfiles add <ruta>...` | Adoptar archivos del perfil activo |\n\
                 | `dotfiles rm <ruta>...` | Dejar de gestionar (devuelve el archivo) |\n\
                 | `dotfiles status` | Estado de los enlaces |\n\
                 | `dotfiles diff <a> <b>` | Diferencias entre perfiles |\n\
                 | `dotfiles new <perfil> --from <otro>` | Clonar un perfil |\n\
                 | `dotfiles git <args>` | Git dentro del repo |\n\n\
                 Los conflictos se respaldan en `~/.local/state/dotfiles/backups/<fecha>/`.\n",
            )?;
        }

        let gitignore = self.paths.repo.join(".gitignore");
        if !gitignore.exists() {
            fs::write(&gitignore, "*.bak\n.DS_Store\n")?;
        }

        let mut logs = Vec::new();
        if git && !self.paths.repo.join(".git").is_dir() {
            let status = Command::new("git")
                .arg("-C")
                .arg(&self.paths.repo)
                .args(["init", "-q"])
                .status()?;
            if status.success() {
                logs.push(format!("repo git inicializado en {}", self.paths.repo.display()));
            }
        }

        if self.active_profile().is_none() {
            fs::write(&self.paths.active_file, format!("{name}\n"))?;
            Self::write_lines(&self.paths.links_file, &[])?;
            logs.push(format!("Perfil '{name}' marcado como activo."));
        }
        logs.push(format!("Repo listo: {}", self.paths.repo.display()));
        logs.push(format!("Perfil '{name}' creado. Añade archivos con:"));
        logs.push("  dotfiles add .bashrc .config/nvim".to_string());
        Ok(logs)
    }

    pub fn use_profile(&self, name: &str) -> Result<Vec<String>> {
        self.need_repo()?;
        let name = if name == "-" {
            self.previous_profile()
                .context("no hay perfil anterior")?
        } else {
            name.to_string()
        };
        if !self.profile_exists(&name) {
            bail!("no existe el perfil '{name}' (dotfiles list)");
        }
        self.ensure_state()?;
        let mut logs = Vec::new();
        let prev = self.active_profile();
        if let Some(prev) = &prev {
            if prev != &name {
                logs.push(format!("Desactivando {prev}..."));
            }
            logs.extend(self.unlink_all()?);
            if prev != &name {
                fs::write(&self.paths.prev_file, format!("{prev}\n"))?;
            }
        }
        fs::write(&self.paths.active_file, format!("{name}\n"))?;
        if !self.paths.links_file.exists() {
            Self::write_lines(&self.paths.links_file, &[])?;
        }
        logs.push(format!("Activando {name}..."));
        logs.extend(self.link_profile(&name)?);
        logs.push(format!("Perfil activo: {name}"));
        Ok(logs)
    }

    pub fn new_profile(&self, name: &str, from: Option<&str>) -> Result<Vec<String>> {
        if !Self::valid_name(name) {
            bail!("nombre inválido: {name}");
        }
        self.need_repo()?;
        if self.profile_exists(name) {
            bail!("el perfil '{name}' ya existe");
        }
        if let Some(from) = from {
            if !self.profile_exists(from) {
                bail!("no existe el perfil origen '{from}'");
            }
        }
        fs::create_dir_all(self.paths.profile_files(name))?;
        if let Some(from) = from {
            self.copy_dir_contents(&self.paths.profile_files(from), &self.paths.profile_files(name))?;
            let from_dirs = self.paths.whole_dirs_file(from);
            if from_dirs.exists() {
                fs::copy(&from_dirs, self.paths.whole_dirs_file(name))?;
            }
            let from_conf = self.paths.profile_conf(from);
            let dest_conf = self.paths.profile_conf(name);
            if from_conf.exists() {
                let text = fs::read_to_string(&from_conf)?;
                let mut out = String::new();
                for line in text.lines() {
                    if line.starts_with("description") {
                        out.push_str(&format!("description = Copia de {from}\n"));
                    } else {
                        out.push_str(line);
                        out.push('\n');
                    }
                }
                fs::write(&dest_conf, out)?;
            }
        }
        let conf = self.paths.profile_conf(name);
        if !conf.exists() {
            fs::write(&conf, format!("description = {name}\n"))?;
        }
        Ok(vec![format!(
            "Perfil '{name}' creado{}.",
            from.map(|f| format!(" a partir de {f}")).unwrap_or_default()
        )])
    }

    pub fn delete_profile(&self, name: &str, yes: bool) -> Result<Vec<String>> {
        self.need_repo()?;
        if !self.profile_exists(name) {
            bail!("no existe el perfil '{name}'");
        }
        if self.active_profile().as_deref() == Some(name) {
            bail!("no borres el perfil activo; cambia antes con 'dotfiles use <otro>'");
        }
        if !yes && !confirm(&format!("¿Borrar el perfil '{name}' y todos sus archivos?"))? {
            bail!("cancelado");
        }
        let trash = self
            .paths
            .backup_root
            .join(format!("deleted-{}", Paths::stamp()));
        fs::create_dir_all(&trash)?;
        fs::rename(self.paths.profile_dir(name), trash.join(name))
            .with_context(|| "no puedo borrar el perfil".to_string())?;
        Ok(vec![format!(
            "Perfil '{name}' movido a {}",
            trash.join(name).display()
        )])
    }

    pub fn diff(&self, a: &str, b: &str) -> Result<Vec<String>> {
        if !self.profile_exists(a) {
            bail!("no existe '{a}'");
        }
        if !self.profile_exists(b) {
            bail!("no existe '{b}'");
        }
        let mut out = Vec::new();
        self.diff_trees(
            &self.paths.profile_files(a),
            &self.paths.profile_files(b),
            "",
            a,
            b,
            &mut out,
        )?;
        Ok(out)
    }

    #[allow(clippy::too_many_arguments)]
    fn diff_trees(
        &self,
        a: &Path,
        b: &Path,
        base: &str,
        aname: &str,
        bname: &str,
        out: &mut Vec<String>,
    ) -> Result<()> {
        let names = |dir: &Path| -> Result<Vec<String>> {
            let mut v = Vec::new();
            for e in Self::sorted_entries(dir)? {
                v.push(e.file_name().to_string_lossy().to_string());
            }
            Ok(v)
        };
        let na = names(a)?;
        let nb = names(b)?;
        for name in &na {
            let rel = if base.is_empty() {
                name.clone()
            } else {
                format!("{base}/{name}")
            };
            if !nb.contains(name) {
                if base.is_empty() {
                    out.push(format!("Only in {aname}: {name}"));
                } else {
                    out.push(format!("Only in {aname}/{base}: {name}"));
                }
                continue;
            }
            let pa = a.join(name);
            let pb = b.join(name);
            if Self::is_dir_no_link(&pa) && Self::is_dir_no_link(&pb) {
                self.diff_trees(&pa, &pb, &rel, aname, bname, out)?;
            } else if !Self::same_content(&pa, &pb) {
                out.push(format!("Files {aname}/{rel} and {bname}/{rel} differ"));
            }
        }
        for name in &nb {
            if !na.contains(name) {
                if base.is_empty() {
                    out.push(format!("Only in {bname}: {name}"));
                } else {
                    out.push(format!("Only in {bname}/{base}: {name}"));
                }
            }
        }
        Ok(())
    }

    fn same_content(a: &Path, b: &Path) -> bool {
        let sa = fs::symlink_metadata(a);
        let sb = fs::symlink_metadata(b);
        match (sa, sb) {
            (Ok(ma), Ok(mb)) => {
                if ma.file_type().is_symlink() || mb.file_type().is_symlink() {
                    return fs::read_link(a).ok() == fs::read_link(b).ok();
                }
                if ma.len() != mb.len() {
                    return false;
                }
                fs::read(a).ok() == fs::read(b).ok()
            }
            _ => false,
        }
    }

    // ----------------------------------------------------------------- archivos

    fn resolve_rel(&self, p: &str) -> Result<String> {
        let raw = PathBuf::from(p);
        let abs = if raw.is_absolute() {
            raw
        } else if Self::exists_or_link(&self.paths.home.join(p)) {
            self.paths.home.join(p)
        } else if Self::exists_or_link(&raw) {
            raw
        } else {
            bail!("no existe: {p}");
        };
        let dir = abs
            .parent()
            .and_then(|d| fs::canonicalize(d).ok())
            .with_context(|| format!("ruta inválida: {p}"))?;
        let abs = dir.join(abs.file_name().unwrap_or_else(|| OsStr::new("")));
        if !Self::exists_or_link(&abs) {
            bail!("no existe: {p}");
        }
        let home = self.paths.home.to_string_lossy().to_string();
        let s = abs.to_string_lossy().to_string();
        let prefix = format!("{}/", home.trim_end_matches('/'));
        if let Some(rel) = s.strip_prefix(&prefix) {
            Ok(rel.to_string())
        } else {
            bail!("fuera de $HOME: {s}");
        }
    }

    /// `cp -a` de un directorio: conserva enlaces simbólicos y permisos.
    fn copy_dir_contents(&self, src: &Path, dst: &Path) -> Result<()> {
        fs::create_dir_all(dst)?;
        for entry in Self::sorted_entries(src)? {
            let name = entry.file_name();
            let from = entry.path();
            let to = dst.join(&name);
            let meta = fs::symlink_metadata(&from)?;
            if meta.file_type().is_symlink() {
                let target = fs::read_link(&from)?;
                let _ = fs::remove_file(&to);
                symlink(target, &to)?;
            } else if meta.is_dir() {
                self.copy_dir_contents(&from, &to)?;
            } else {
                fs::copy(&from, &to)?;
                let _ = fs::set_permissions(&to, meta.permissions());
            }
        }
        Ok(())
    }

    /// `cp -aL` seguido de borrar el origen: copia el contenido real de un enlace.
    fn copy_follow(&self, src: &Path, dst: &Path) -> Result<()> {
        let meta = fs::metadata(src)?;
        if meta.is_dir() {
            fs::create_dir_all(dst)?;
            for entry in Self::sorted_entries(src)? {
                self.copy_follow(&entry.path(), &dst.join(entry.file_name()))?;
            }
        } else {
            if let Some(parent) = dst.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(src, dst)?;
        }
        Ok(())
    }

    fn adopt_path(&self, src: &Path, dst: &Path) -> Result<()> {
        if Self::is_symlink(src) {
            self.copy_follow(src, dst)?;
            fs::remove_file(src)?;
        } else {
            if let Some(parent) = dst.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::rename(src, dst)?;
        }
        Ok(())
    }

    fn merge_into_repo(&self, src: &Path, dst: &Path) -> Result<()> {
        for entry in Self::sorted_entries(src)? {
            let name = entry.file_name();
            let child = entry.path();
            let target = dst.join(&name);
            if Self::is_symlink(&child)
                && Self::resolve(&child) == Self::resolve(&target)
                && Self::exists_or_link(&target)
            {
                continue;
            } else if Self::exists_or_link(&target) {
                if Self::is_dir_no_link(&target) && Self::is_dir_no_link(&child) {
                    self.merge_into_repo(&child, &target)?;
                } else {
                    bail!(
                        "conflicto al fusionar: {} ya existe en el perfil",
                        name.to_string_lossy()
                    );
                }
            } else {
                self.adopt_path(&child, &target)?;
            }
        }
        let _ = fs::remove_dir(src);
        Ok(())
    }

    pub fn add(&self, paths: &[String], into: Option<&str>, split: bool) -> Result<Vec<String>> {
        if paths.is_empty() {
            bail!("uso: dotfiles add <ruta>... [--into <perfil>] [--split]");
        }
        self.need_repo()?;
        let profile = match into {
            Some(p) => p.to_string(),
            None => self
                .active_profile()
                .context("no hay perfil activo; usa --into <perfil> o 'dotfiles use'")?,
        };
        if !self.profile_exists(&profile) {
            bail!("no existe el perfil '{profile}'");
        }
        let repo_rel = self
            .paths
            .repo
            .strip_prefix(&self.paths.home)
            .ok()
            .map(|p| p.to_string_lossy().to_string())
            .filter(|s| !s.is_empty());

        let mut logs = Vec::new();
        for p in paths {
            let rel = self.resolve_rel(p)?;
            if let Some(rr) = &repo_rel {
                if rel == *rr || rel.starts_with(&format!("{rr}/")) {
                    bail!("no puedo gestionar el propio repo: {rel}");
                }
            }
            if rel == ".local/state/dotfiles" || rel.starts_with(".local/state/dotfiles/") {
                bail!("no puedo gestionar el estado interno: {rel}");
            }
            let src = self.paths.home.join(&rel);
            let dst = self.paths.profile_files(&profile).join(&rel);

            if self.is_ours(&src) {
                logs.push(format!("aviso: ya gestionado: {rel}"));
                continue;
            }
            if Self::exists_or_link(&dst) {
                if Self::is_dir_no_link(&dst) && Self::is_dir_no_link(&src) {
                    if self.is_whole_dir(&profile, &rel) {
                        bail!(
                            "'{rel}' está enlazado completo; edita {}",
                            self.paths.whole_dirs_file(&profile).display()
                        );
                    }
                    self.merge_into_repo(&src, &dst)?;
                    logs.extend(self.link_tree(&profile, &dst, &rel)?);
                    logs.push(format!("  ~ {rel}/ (fusionado con el perfil)"));
                } else {
                    logs.extend(self.link_item(&dst, &src)?);
                    logs.push(format!("  ~ {rel} (ya estaba en el perfil, enlazado)"));
                }
                continue;
            }

            if let Some(parent) = dst.parent() {
                fs::create_dir_all(parent)?;
            }
            self.adopt_path(&src, &dst)?;
            if dst.is_dir() && !Self::is_symlink(&dst) {
                if split {
                    fs::create_dir_all(&src)?;
                    logs.extend(self.link_tree(&profile, &dst, &rel)?);
                    logs.push(format!("  + {rel}/ (archivo por archivo)"));
                } else {
                    symlink(&dst, &src)?;
                    self.record_link(&src)?;
                    self.set_whole_dir(&profile, &rel)?;
                    logs.push(format!("  + {rel}/ (directorio completo)"));
                }
            } else {
                symlink(&dst, &src)?;
                self.record_link(&src)?;
                logs.push(format!("  + {rel}"));
            }
        }
        logs.push(format!("Añadido al perfil {profile}."));
        Ok(logs)
    }

    pub fn rm(&self, paths: &[String], yes: bool) -> Result<Vec<String>> {
        if paths.is_empty() {
            bail!("uso: dotfiles rm <ruta>... [-y]");
        }
        self.need_repo()?;
        let profile = self
            .active_profile()
            .context("no hay perfil activo")?;
        if !yes && !confirm(&format!(
            "¿Dejar de gestionar {} ruta(s) y devolverlas a $HOME?",
            paths.len()
        ))? {
            bail!("cancelado");
        }
        let home = self.paths.home.to_string_lossy().to_string();
        let prefix = format!("{}/", home.trim_end_matches('/'));
        let mut logs = Vec::new();
        for p in paths {
            let rel = p.strip_prefix(&prefix).unwrap_or(p).to_string();
            let dst = self.paths.profile_files(&profile).join(&rel);
            let src = self.paths.home.join(&rel);
            if !Self::exists_or_link(&dst) {
                logs.push(format!("aviso: no está en el perfil: {rel}"));
                continue;
            }
            if self.is_ours(&src) {
                let _ = fs::remove_file(&src);
            }
            self.make_parent(&src)?;
            fs::rename(&dst, &src).with_context(|| format!("no puedo devolver {rel}"))?;
            self.unset_whole_dir(&profile, &rel)?;
            let mut links = Self::read_lines(&self.paths.links_file);
            let s = src.to_string_lossy().to_string();
            links.retain(|l| l != &s);
            Self::write_lines(&self.paths.links_file, &links)?;
            logs.push(format!("  - {rel}"));
        }
        Ok(logs)
    }

    // ------------------------------------------------------------------ estado

    pub fn status(&self) -> Result<StatusReport> {
        self.need_repo()?;
        let profile = self
            .active_profile()
            .context("no hay perfil activo")?;
        let mut entries = Vec::new();
        self.status_tree(&profile, &self.paths.profile_files(&profile), "", &mut entries)?;
        let ok = entries.iter().filter(|e| e.kind == StatusKind::Ok).count();
        let bad = entries.len() - ok;
        Ok(StatusReport {
            profile,
            ok,
            bad,
            entries,
        })
    }

    fn status_tree(
        &self,
        profile: &str,
        dir: &Path,
        base: &str,
        out: &mut Vec<StatusEntry>,
    ) -> Result<()> {
        for entry in Self::sorted_entries(dir)? {
            let name = entry.file_name().to_string_lossy().to_string();
            let rel = if base.is_empty() {
                name
            } else {
                format!("{base}/{name}")
            };
            if self.is_excluded(profile, &rel) {
                continue;
            }
            let dest = self.paths.home.join(&rel);
            let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
            if is_dir && !self.is_whole_dir(profile, &rel) {
                self.status_tree(profile, &entry.path(), &rel, out)?;
            } else if Self::is_symlink(&dest)
                && Self::resolve(&dest) == Self::resolve(&entry.path())
            {
                out.push(StatusEntry {
                    rel,
                    kind: StatusKind::Ok,
                });
            } else if Self::exists_or_link(&dest) {
                out.push(StatusEntry {
                    rel,
                    kind: StatusKind::Conflict,
                });
            } else {
                out.push(StatusEntry {
                    rel,
                    kind: StatusKind::Missing,
                });
            }
        }
        Ok(())
    }

    pub fn links_report(&self) -> LinksReport {
        let profile = self.active_profile().unwrap_or_default();
        let links = Self::read_lines(&self.paths.links_file)
            .into_iter()
            .map(|s| {
                let path = PathBuf::from(&s);
                if !Self::is_symlink(&path) {
                    return LinkEntry {
                        path,
                        target: None,
                        ok: false,
                    };
                }
                let target = fs::read_link(&path).ok();
                let ok = target.as_ref().map(|t| t.exists()).unwrap_or(false);
                LinkEntry { path, target, ok }
            })
            .collect();
        LinksReport { profile, links }
    }

    pub fn link(&self) -> Result<Vec<String>> {
        self.need_repo()?;
        let profile = self
            .active_profile()
            .context("no hay perfil activo")?;
        self.ensure_state()?;
        self.unlink_all()?;
        let mut logs = self.link_profile(&profile)?;
        logs.push(format!("Enlaces reparados para {profile}."));
        Ok(logs)
    }

    pub fn unlink(&self, yes: bool) -> Result<Vec<String>> {
        self.need_repo()?;
        if !yes
            && !confirm("¿Quitar todos los enlaces del gestor? (los archivos siguen en el repo)")?
        {
            bail!("cancelado");
        }
        let mut logs = self.unlink_all()?;
        logs.push("Enlaces eliminados.".to_string());
        Ok(logs)
    }

    pub fn edit(&self, profile: Option<&str>) -> Result<()> {
        self.need_repo()?;
        let profile = match profile {
            Some(p) => p.to_string(),
            None => self
                .active_profile()
                .context("no hay perfil activo")?,
        };
        if !self.profile_exists(&profile) {
            bail!("no existe '{profile}'");
        }
        let editor = env::var("EDITOR").unwrap_or_else(|_| "vi".to_string());
        let status = Command::new(&editor)
            .arg(self.paths.profile_dir(&profile))
            .status()
            .with_context(|| format!("no puedo ejecutar el editor '{editor}'"))?;
        if !status.success() {
            bail!("el editor terminó con error");
        }
        Ok(())
    }

    pub fn backups(&self) -> Result<Vec<Backup>> {
        self.ensure_state()?;
        let mut out = Vec::new();
        if !self.paths.backup_root.is_dir() {
            return Ok(out);
        }
        for entry in Self::sorted_entries(&self.paths.backup_root)? {
            if !entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                continue;
            }
            let path = entry.path();
            let size = dir_size(&path);
            let modified = fs::metadata(&path).and_then(|m| m.modified()).ok();
            out.push(Backup {
                name: entry.file_name().to_string_lossy().to_string(),
                path,
                size,
                modified,
            });
        }
        Ok(out)
    }

    pub fn doctor(&self) -> DoctorReport {
        let checks = std::cell::RefCell::new(Vec::new());
        let errors = std::cell::Cell::new(0usize);
        let ok = |msg: String| {
            checks.borrow_mut().push(DoctorCheck {
                level: CheckLevel::Ok,
                message: msg,
            })
        };
        let warn = |msg: String| {
            checks.borrow_mut().push(DoctorCheck {
                level: CheckLevel::Warn,
                message: msg,
            })
        };
        let bad = |msg: String| {
            checks.borrow_mut().push(DoctorCheck {
                level: CheckLevel::Bad,
                message: msg,
            });
            errors.set(errors.get() + 1);
        };

        if self.paths.repo.is_dir() {
            ok(format!("repo: {}", self.paths.repo.display()));
        } else {
            bad(format!("no existe el repo: {}", self.paths.repo.display()));
        }
        if self.paths.profiles.is_dir() {
            ok(format!("perfiles: {}", self.paths.profiles.display()));
        } else {
            bad(format!("no existe {}", self.paths.profiles.display()));
        }
        if self.paths.repo.join(".git").is_dir() {
            ok("repo git inicializado".to_string());
        } else {
            warn("sin git (dotfiles init --git)".to_string());
        }

        match self.active_profile() {
            None => bad("no hay perfil activo".to_string()),
            Some(act) if !self.profile_exists(&act) => {
                bad(format!("el perfil activo no existe: {act}"))
            }
            Some(act) => ok(format!("perfil activo: {act}")),
        }

        let path_var = env::var("PATH").unwrap_or_default();
        let bin = self.paths.home.join(".local/bin").to_string_lossy().to_string();
        if path_var.split(':').any(|p| p == bin) {
            ok("~/.local/bin en PATH".to_string());
        } else {
            warn("~/.local/bin no está en PATH".to_string());
        }

        let links = Self::read_lines(&self.paths.links_file);
        let n = links.len();
        let mut broken = 0usize;
        for d in &links {
            let path = PathBuf::from(d);
            if !Self::is_symlink(&path) {
                bad(format!("enlace ausente: {}", path.display()));
                broken += 1;
                continue;
            }
            let Ok(target) = fs::read_link(&path) else {
                bad(format!("enlace ilegible: {}", path.display()));
                broken += 1;
                continue;
            };
            let repo = self.paths.repo.to_string_lossy();
            let prefix = format!("{}/", repo.trim_end_matches('/'));
            if target.to_string_lossy().starts_with(&prefix) {
                if !target.exists() {
                    bad(format!(
                        "enlace roto: {} -> {}",
                        path.display(),
                        target.display()
                    ));
                    broken += 1;
                }
            } else {
                warn(format!(
                    "enlace ajeno registrado: {} -> {}",
                    path.display(),
                    target.display()
                ));
            }
        }
        if broken == 0 {
            ok(format!("enlaces registrados correctos ({n})"));
        }

        if let Some(act) = self.active_profile() {
            if self.profile_exists(&act) {
                let mut entries = Vec::new();
                let _ = self.status_tree(
                    &act,
                    &self.paths.profile_files(&act),
                    "",
                    &mut entries,
                );
                let bad_n = entries
                    .iter()
                    .filter(|e| e.kind != StatusKind::Ok)
                    .count();
                if bad_n == 0 {
                    ok(format!(
                        "cobertura del perfil: {} entrada(s) enlazadas",
                        entries.len()
                    ));
                } else {
                    bad(format!(
                        "cobertura del perfil: {bad_n} entrada(s) sin enlazar (dotfiles link)"
                    ));
                }
            }
        }

        {
            let mut sorted = links.clone();
            sorted.sort();
            let mut dup = 0usize;
            for w in sorted.windows(2) {
                if w[0] == w[1] {
                    dup += 1;
                }
            }
            if dup == 0 {
                ok("sin entradas duplicadas".to_string());
            } else {
                bad(format!("{dup} enlace(s) duplicado(s) en el estado"));
            }
        }

        if self.paths.backup_root.is_dir() {
            let backups = self.backups().unwrap_or_default();
            let size: u64 = backups.iter().map(|b| b.size).sum();
            ok(format!(
                "backups: {} ({})",
                backups.len(),
                human_size(size)
            ));
        }

        if self.paths.repo.join("Cargo.toml").is_file()
            && self.paths.repo.join("src/manager.rs").is_file()
        {
            ok("fuente Rust en el repo (src/)".to_string());
        } else {
            warn("falta la fuente Rust en el repo".to_string());
        }

        if self.paths.repo.join(".git").is_dir() {
            let out = Command::new("git")
                .arg("-C")
                .arg(&self.paths.repo)
                .args(["status", "--porcelain"])
                .output();
            match out {
                Ok(o) => {
                    let dirty = String::from_utf8_lossy(&o.stdout)
                        .lines()
                        .filter(|l| !l.trim().is_empty())
                        .count();
                    if dirty == 0 {
                        ok("git limpio".to_string());
                    } else {
                        warn(format!("git con {dirty} cambio(s) sin commitear"));
                    }
                }
                Err(_) => warn("no puedo ejecutar git".to_string()),
            }
        }

        DoctorReport {
            checks: checks.into_inner(),
            errors: errors.get(),
        }
    }

    // ----------------------------------------------------------------- backups

    pub fn undo(&self, which: Option<&str>, force: bool, list: bool) -> Result<Vec<String>> {
        self.ensure_state()?;
        let mut dirs: Vec<PathBuf> = Self::sorted_entries(&self.paths.backup_root)?
            .into_iter()
            .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
            .map(|e| e.path())
            .collect();
        dirs.sort();

        if list || dirs.is_empty() {
            if dirs.is_empty() {
                return Ok(vec!["No hay backups.".to_string()]);
            }
            let mut out = vec!["Backups (más reciente al final)".to_string()];
            out.extend(
                dirs.iter()
                    .map(|d| format!("  {}", d.file_name().unwrap_or_default().to_string_lossy())),
            );
            return Ok(out);
        }

        let dir = match which {
            None => dirs.last().unwrap().clone(),
            Some(w) => {
                let candidate = self.paths.backup_root.join(w);
                if candidate.is_dir() {
                    candidate
                } else if Path::new(w).is_dir() {
                    PathBuf::from(w)
                } else {
                    bail!("backup no encontrado: {w} (dotfiles undo -l)");
                }
            }
        };
        let name = dir
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let mut logs = vec![format!("Restaurando {name}...")];

        if name.starts_with("deleted-") {
            let mut restored = 0usize;
            for entry in Self::sorted_entries(&dir)? {
                if !entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                    continue;
                }
                let pn = entry.file_name().to_string_lossy().to_string();
                if self.paths.profiles.join(&pn).exists() {
                    logs.push(format!("aviso: el perfil '{pn}' ya existe, omitido"));
                    continue;
                }
                fs::rename(entry.path(), self.paths.profiles.join(&pn))?;
                logs.push(format!("  ↩ perfil {pn}"));
                restored += 1;
            }
            let _ = fs::remove_dir(&dir);
            if restored == 0 {
                logs.push("aviso: no se restauró nada".to_string());
            }
            return Ok(logs);
        }

        let mut files = Vec::new();
        collect_restore_files(&dir, &mut files)?;
        let mut restored = 0usize;
        let mut skipped = 0usize;
        for src in files {
            let rel = src.strip_prefix(&dir).unwrap_or(&src);
            let dest = self.paths.home.join(rel);
            if Self::exists_or_link(&dest) {
                if self.is_ours(&dest) {
                    let _ = fs::remove_file(&dest);
                } else if force {
                    let _ = if Self::is_dir_no_link(&dest) {
                        fs::remove_dir_all(&dest)
                    } else {
                        fs::remove_file(&dest)
                    };
                } else {
                    logs.push(format!(
                        "aviso: existe y no es del gestor, omitido: {} (usa --force)",
                        rel.display()
                    ));
                    skipped += 1;
                    continue;
                }
            }
            self.make_parent(&dest)?;
            fs::rename(&src, &dest)
                .with_context(|| format!("no puedo restaurar {}", rel.display()))?;
            let mut links = Self::read_lines(&self.paths.links_file);
            let s = dest.to_string_lossy().to_string();
            links.retain(|l| l != &s);
            Self::write_lines(&self.paths.links_file, &links)?;
            logs.push(format!("  ↩ {}", rel.display()));
            restored += 1;
        }
        remove_empty_dirs(&dir);
        logs.push(format!(
            "Restaurado(s) {restored} archivo(s){}.",
            if skipped > 0 {
                format!(", {skipped} omitido(s)")
            } else {
                String::new()
            }
        ));
        Ok(logs)
    }

    pub fn prune(&self, days: u64, yes: bool) -> Result<Vec<String>> {
        self.ensure_state()?;
        let cutoff = SystemTime::now()
            .checked_sub(Duration::from_secs(days.saturating_mul(86_400)))
            .unwrap_or(SystemTime::UNIX_EPOCH);
        let mut old = Vec::new();
        for entry in Self::sorted_entries(&self.paths.backup_root)? {
            if !entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                continue;
            }
            if let Ok(meta) = entry.metadata() {
                if let Ok(modified) = meta.modified() {
                    if modified < cutoff {
                        old.push(entry.path());
                    }
                }
            }
        }
        if old.is_empty() {
            return Ok(vec![format!(
                "Nada que borrar (backups con más de {days} días)."
            )]);
        }
        let mut logs = Vec::new();
        for d in &old {
            logs.push(format!(
                "  {}  {}",
                d.file_name().unwrap_or_default().to_string_lossy(),
                human_size(dir_size(d))
            ));
        }
        if !yes && !confirm(&format!("¿Borrar {} backup(s)?", old.len()))? {
            bail!("cancelado");
        }
        for d in &old {
            fs::remove_dir_all(d)?;
        }
        logs.push(format!("Eliminado(s) {} backup(s).", old.len()));
        Ok(logs)
    }

    // -------------------------------------------------------------------- git

    pub fn git(&self, args: &[String]) -> Result<i32> {
        self.need_repo()?;
        let status = Command::new("git")
            .arg("-C")
            .arg(&self.paths.repo)
            .args(args)
            .status()
            .context("no puedo ejecutar git")?;
        Ok(status.code().unwrap_or(1))
    }

    pub fn self_copy(&self) -> Result<Vec<String>> {
        Ok(vec![
            "El gestor Rust vive en el propio repo (Cargo.toml + src/).".to_string(),
            "No hay una copia que guardar; usa git para versionarlo.".to_string(),
        ])
    }
}

// ---------------------------------------------------------------- auxiliares

fn dir_size(path: &Path) -> u64 {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return 0;
    };
    if meta.file_type().is_symlink() {
        return 0;
    }
    if meta.is_file() {
        return meta.len();
    }
    let mut total = 0;
    if let Ok(entries) = fs::read_dir(path) {
        for e in entries.flatten() {
            total += dir_size(&e.path());
        }
    }
    total
}

fn human_size(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "K", "M", "G", "T"];
    let mut v = bytes as f64;
    let mut i = 0;
    while v >= 1024.0 && i + 1 < UNITS.len() {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{}B", bytes)
    } else {
        format!("{v:.1}{}", UNITS[i])
    }
}

fn collect_restore_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let meta = fs::symlink_metadata(entry.path())?;
        if meta.file_type().is_symlink() || meta.is_file() {
            out.push(entry.path());
        } else if meta.is_dir() {
            collect_restore_files(&entry.path(), out)?;
        }
    }
    Ok(())
}

fn remove_empty_dirs(dir: &Path) {
    if let Ok(entries) = fs::read_dir(dir) {
        for e in entries.flatten() {
            if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                remove_empty_dirs(&e.path());
            }
        }
    }
    let _ = fs::remove_dir(dir);
}

pub fn confirm(prompt: &str) -> Result<bool> {
    if env::var("YES").ok().as_deref() == Some("1") {
        return Ok(true);
    }
    if !io::stdin().is_terminal() {
        return Ok(false);
    }
    print!("{prompt} [s/N] ");
    io::stdout().flush()?;
    let mut line = String::new();
    io::stdin().read_line(&mut line)?;
    let ans = line.trim().to_lowercase();
    Ok(ans == "s" || ans == "y" || ans == "si" || ans == "sí")
}
