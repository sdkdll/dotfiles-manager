//! Rutas y estado del gestor (compatibles con el CLI en bash).

use std::env;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct Paths {
    pub home: PathBuf,
    pub repo: PathBuf,
    pub profiles: PathBuf,
    pub state: PathBuf,
    pub active_file: PathBuf,
    pub prev_file: PathBuf,
    pub links_file: PathBuf,
    pub dirs_file: PathBuf,
    pub backup_root: PathBuf,
}

impl Paths {
    pub fn discover() -> Self {
        let home = env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/"));
        let repo = env::var_os("DOTFILES_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join("dotfiles"));
        let state = env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".local/state"))
            .join("dotfiles");
        Self {
            profiles: repo.join("profiles"),
            active_file: state.join("active"),
            prev_file: state.join("previous"),
            links_file: state.join("links"),
            dirs_file: state.join("dirs"),
            backup_root: state.join("backups"),
            state,
            repo,
            home,
        }
    }

    pub fn profile_dir(&self, name: &str) -> PathBuf {
        self.profiles.join(name)
    }

    pub fn profile_files(&self, name: &str) -> PathBuf {
        self.profile_dir(name).join("files")
    }

    pub fn profile_conf(&self, name: &str) -> PathBuf {
        self.profile_dir(name).join("profile.conf")
    }

    pub fn whole_dirs_file(&self, name: &str) -> PathBuf {
        self.profile_dir(name).join("dirs")
    }

    pub fn stamp() -> String {
        chrono::Local::now().format("%Y%m%d-%H%M%S").to_string()
    }
}
