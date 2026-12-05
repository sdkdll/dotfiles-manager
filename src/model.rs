//! Modelos que usa la interfaz.

use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct Profile {
    pub name: String,
    pub description: String,
    pub active: bool,
    pub entries: usize,
    pub whole_dirs: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusKind {
    Ok,
    Conflict,
    Missing,
}

#[derive(Debug, Clone)]
pub struct StatusEntry {
    pub rel: String,
    pub kind: StatusKind,
}

#[derive(Debug, Clone)]
pub struct StatusReport {
    pub profile: String,
    pub ok: usize,
    pub bad: usize,
    pub entries: Vec<StatusEntry>,
}

#[derive(Debug, Clone)]
pub struct LinksReport {
    pub profile: String,
    pub links: Vec<LinkEntry>,
}

#[derive(Debug, Clone)]
pub struct LinkEntry {
    pub path: PathBuf,
    pub target: Option<PathBuf>,
    pub ok: bool,
}

#[derive(Debug, Clone)]
pub struct Backup {
    pub name: String,
    pub path: PathBuf,
    pub size: u64,
    pub modified: Option<std::time::SystemTime>,
}

#[derive(Debug, Clone)]
pub struct DoctorReport {
    pub checks: Vec<DoctorCheck>,
    pub errors: usize,
}

#[derive(Debug, Clone)]
pub struct DoctorCheck {
    pub level: CheckLevel,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckLevel {
    Ok,
    Warn,
    Bad,
}
