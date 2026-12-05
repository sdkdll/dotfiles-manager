mod gui;

use std::io::IsTerminal;

use anyhow::{bail, Context, Result};
use dotfiles_core::manager::Manager;
use dotfiles_core::model::{CheckLevel, StatusKind};

const VERSION: &str = "2.0.0";

fn main() {
    let code = run();
    std::process::exit(code);
}

fn run() -> i32 {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("");

    if matches!(cmd, "" | "help" | "-h" | "--help") {
        usage();
        return 0;
    }
    if matches!(cmd, "version" | "--version" | "-V") {
        println!("dotfiles {VERSION}");
        return 0;
    }
    if cmd == "gui" {
        return match gui::run() {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("error: {e:#}");
                1
            }
        };
    }

    let manager = Manager::new();
    match dispatch(&manager, cmd, &args[1..]) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e:#}");
            1
        }
    }
}

fn dispatch(manager: &Manager, cmd: &str, args: &[String]) -> Result<i32> {
    match cmd {
        "init" => {
            let (mut name, mut git) = ("default".to_string(), false);
            let mut i = 0;
            while i < args.len() {
                match args[i].as_str() {
                    "--git" => git = true,
                    a if a.starts_with('-') => bail!("opción desconocida: {a}"),
                    a => name = a.to_string(),
                }
                i += 1;
            }
            print_logs(&manager.init(&name, git)?);
            Ok(0)
        }
        "list" | "ls" => {
            cmd_list(manager)?;
            Ok(0)
        }
        "current" => {
            match manager.active_profile() {
                Some(p) => println!("{p}"),
                None => bail!("no hay perfil activo (dotfiles use <perfil>)"),
            }
            Ok(0)
        }
        "use" | "switch" => {
            let profile = args.first().context("uso: dotfiles use <perfil>")?;
            print_logs(&manager.use_profile(profile)?);
            Ok(0)
        }
        "new" => {
            let (mut name, mut from) = (String::new(), None);
            let mut i = 0;
            while i < args.len() {
                match args[i].as_str() {
                    "--from" => {
                        i += 1;
                        from = Some(
                            args.get(i)
                                .context("falta el perfil después de --from")?
                                .clone(),
                        );
                    }
                    a if a.starts_with('-') => bail!("opción desconocida: {a}"),
                    a => name = a.to_string(),
                }
                i += 1;
            }
            if name.is_empty() {
                bail!("uso: dotfiles new <perfil> [--from <perfil>]");
            }
            print_logs(&manager.new_profile(&name, from.as_deref())?);
            Ok(0)
        }
        "delete" | "remove-profile" => {
            let (mut name, mut yes) = (String::new(), false);
            for a in args {
                match a.as_str() {
                    "-y" | "--yes" => yes = true,
                    x if x.starts_with('-') => bail!("opción desconocida: {x}"),
                    x => name = x.to_string(),
                }
            }
            if name.is_empty() {
                bail!("uso: dotfiles delete <perfil> [-y]");
            }
            print_logs(&manager.delete_profile(&name, yes)?);
            Ok(0)
        }
        "add" | "adopt" => {
            let (mut into, mut split, mut paths) = (None, false, Vec::new());
            let mut i = 0;
            while i < args.len() {
                match args[i].as_str() {
                    "--into" => {
                        i += 1;
                        into = Some(
                            args.get(i)
                                .context("falta el perfil después de --into")?
                                .clone(),
                        );
                    }
                    "--split" => split = true,
                    x if x.starts_with("-") && paths.is_empty() => {
                        bail!("opción desconocida: {x}")
                    }
                    x => paths.push(x.to_string()),
                }
                i += 1;
            }
            if paths.is_empty() {
                bail!("uso: dotfiles add <ruta>... [--into <perfil>] [--split]");
            }
            print_logs(&manager.add(&paths, into.as_deref(), split)?);
            Ok(0)
        }
        "rm" | "unmanage" => {
            let (mut yes, mut paths) = (false, Vec::new());
            for a in args {
                match a.as_str() {
                    "-y" | "--yes" => yes = true,
                    x if x.starts_with('-') => bail!("opción desconocida: {x}"),
                    x => paths.push(x.to_string()),
                }
            }
            if paths.is_empty() {
                bail!("uso: dotfiles rm <ruta>... [-y]");
            }
            print_logs(&manager.rm(&paths, yes)?);
            Ok(0)
        }
        "status" | "st" => {
            cmd_status(manager)?;
            Ok(0)
        }
        "link" | "relink" => {
            print_logs(&manager.link()?);
            Ok(0)
        }
        "unlink" => {
            let yes = args.iter().any(|a| a == "-y" || a == "--yes");
            print_logs(&manager.unlink(yes)?);
            Ok(0)
        }
        "diff" => {
            let a = args.first().context("uso: dotfiles diff <perfil-a> <perfil-b>")?;
            let b = args
                .get(1)
                .context("uso: dotfiles diff <perfil-a> <perfil-b>")?;
            for line in manager.diff(a, b)? {
                println!("{line}");
            }
            Ok(0)
        }
        "edit" => {
            manager.edit(args.first().map(String::as_str))?;
            Ok(0)
        }
        "backups" => {
            let backups = manager.backups()?;
            if backups.is_empty() {
                println!("sin backups");
            } else {
                for b in backups {
                    println!("  {}", b.path.display());
                }
            }
            Ok(0)
        }
        "doctor" | "check" => {
            let report = manager.doctor();
            for check in &report.checks {
                let (icon, color) = match check.level {
                    CheckLevel::Ok => ("✓", "32"),
                    CheckLevel::Warn => ("!", "33"),
                    CheckLevel::Bad => ("✗", "31"),
                };
                println!("  {} {}", colorize(color, icon), check.message);
            }
            println!();
            if report.errors == 0 {
                println!("{}", colorize("32", "Todo correcto."));
                Ok(0)
            } else {
                println!(
                    "{}",
                    colorize("31", &format!("{} problema(s) detectado(s).", report.errors))
                );
                Ok(1)
            }
        }
        "undo" | "restore" => {
            let (mut force, mut list, mut which) = (false, false, None);
            let mut i = 0;
            while i < args.len() {
                match args[i].as_str() {
                    "-f" | "--force" => force = true,
                    "-l" | "--list" => list = true,
                    x if x.starts_with('-') => bail!("opción desconocida: {x}"),
                    x => which = Some(x.to_string()),
                }
                i += 1;
            }
            print_logs(&manager.undo(which.as_deref(), force, list)?);
            Ok(0)
        }
        "prune" | "clean" => {
            let (mut days, mut yes) = (30u64, false);
            let mut i = 0;
            while i < args.len() {
                match args[i].as_str() {
                    "--days" => {
                        i += 1;
                        days = args
                            .get(i)
                            .context("falta el número después de --days")?
                            .parse()
                            .context("días inválidos")?;
                    }
                    "-y" | "--yes" => yes = true,
                    x if x.starts_with('-') => bail!("opción desconocida: {x}"),
                    _ => bail!("uso: dotfiles prune [--days N] [-y]"),
                }
                i += 1;
            }
            print_logs(&manager.prune(days, yes)?);
            Ok(0)
        }
        "self" => {
            print_logs(&manager.self_copy()?);
            Ok(0)
        }
        "git" => manager.git(args),
        other => bail!("comando desconocido: {other} (prueba 'dotfiles help')"),
    }
}

fn cmd_list(manager: &Manager) -> Result<()> {
    let profiles = manager.list()?;
    println!(
        "{} {}",
        colorize("1", "Perfiles"),
        colorize("2", &format!("({})", manager.paths.repo.display()))
    );
    if profiles.is_empty() {
        println!("  (ninguno todavía: dotfiles init)");
    }
    for p in &profiles {
        if p.active {
            println!(
                "  {} {:<20} {}",
                colorize("32", "*"),
                p.name,
                colorize("2", &p.description)
            );
        } else {
            println!("    {:<20} {}", p.name, colorize("2", &p.description));
        }
    }
    if let Some(active) = manager.active_profile() {
        println!();
        println!("Activo: {}", colorize("36", &active));
    }
    Ok(())
}

fn cmd_status(manager: &Manager) -> Result<()> {
    let Some(profile) = manager.active_profile() else {
        println!("No hay perfil activo.");
        return Ok(());
    };
    let report = manager.status()?;
    println!(
        "{} {}",
        colorize("1", "Perfil activo:"),
        colorize("36", &profile)
    );
    for entry in &report.entries {
        match entry.kind {
            StatusKind::Conflict => println!(
                "  {} {}  {}",
                colorize("31", "✗"),
                entry.rel,
                colorize("2", "(conflicto: existe y no enlaza al repo)")
            ),
            StatusKind::Missing => println!(
                "  {} {}  {}",
                colorize("33", "!"),
                entry.rel,
                colorize("2", "(falta enlace)")
            ),
            StatusKind::Ok => {}
        }
    }
    println!();
    println!(
        "  {} correctos, {} incidencias",
        colorize("32", &report.ok.to_string()),
        colorize("31", &report.bad.to_string())
    );
    if report.bad > 0 {
        println!(
            "  Repara con: {}",
            colorize("36", &format!("dotfiles use {profile}"))
        );
    }
    Ok(())
}

fn print_logs(logs: &[String]) {
    for line in logs {
        if line.starts_with("aviso:") {
            println!("{}", colorize("33", line));
        } else {
            println!("{line}");
        }
    }
}

fn colorize(code: &str, text: &str) -> String {
    let enabled = std::io::stdout().is_terminal()
        && std::env::var_os("NO_COLOR").map(|v| v.is_empty()).unwrap_or(true);
    if enabled {
        format!("\x1b[{code}m{text}\x1b[0m")
    } else {
        text.to_string()
    }
}

fn usage() {
    println!(
        "dotfiles {VERSION} — gestor de dotfiles multi-perfil\n\n\
Uso: dotfiles <comando> [opciones]\n\n\
Perfiles\n\
  list                        Lista los perfiles\n\
  current                     Muestra el perfil activo\n\
  use <perfil>                Cambia al perfil <perfil> ('use -' vuelve al anterior)\n\
  new <perfil> [--from <p>]   Crea un perfil (opcionalmente copiando otro)\n\
  delete <perfil> [-y]        Borra un perfil (mueve a backups)\n\
  diff <a> <b>                Compara dos perfiles\n\n\
Archivos\n\
  add <ruta>... [--into <p>]  Adopta archivos/dirs en el perfil activo\n\
                              (los dirs se enlazan completos; --split: por archivo)\n\
  rm <ruta>... [-y]           Deja de gestionar y devuelve el archivo\n\
  status                      Comprueba el estado de los enlaces\n\
  link                        Re-crea/repáralos enlaces del perfil activo\n\
  unlink                      Quita todos los enlaces (sin borrar el repo)\n\
  edit [perfil]               Abre el perfil en $EDITOR\n\n\
Interfaz\n\
  gui                         Abre la interfaz gráfica GTK4\n\n\
Mantenimiento\n\
  doctor                      Diagnóstico de repo, enlaces y estado\n\
  undo [-l] [backup] [-f]     Restaura el último backup (o el indicado)\n\
  prune [--days N] [-y]       Borra backups antiguos (por defecto 30 días)\n\n\
Repositorio\n\
  init [perfil] [--git]       Crea el repo y el perfil inicial\n\
  git <args>                  Ejecuta git dentro del repo\n\
  self                        Guarda una copia del gestor en el repo (tools/)\n\
  backups                     Lista las copias de seguridad\n\n\
Entorno\n\
  DOTFILES_HOME               Ruta del repo (por defecto ~/dotfiles)\n\
  NO_COLOR                    Desactiva el color\n"
    );
}
