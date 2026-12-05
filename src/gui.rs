//! Interfaz gráfica del gestor (GTK4 + libadwaita).

use std::cell::{Cell, RefCell};
use std::process::Command;
use std::rc::Rc;

use adw::prelude::*;
use gtk4 as gtk;
use gtk::gio;
use libadwaita as adw;

use dotfiles_core::manager::Manager;
use dotfiles_core::model::{Backup, CheckLevel, Profile, StatusKind};

pub fn run() -> anyhow::Result<()> {
    let app = adw::Application::builder()
        .application_id("io.github.chajuu.Dotfiles")
        .flags(gio::ApplicationFlags::empty())
        .build();

    app.connect_activate(|app| {
        let ui = App::new(app);
        ui.connect();
        ui.window.present();
        ui.refresh();
    });

    app.run_with_args::<&str>(&[]);
    Ok(())
}

struct App {
    window: adw::ApplicationWindow,
    manager: Manager,
    toast: adw::ToastOverlay,

    profiles_list: gtk::ListBox,

    status_box: gtk::Box,
    files_box: gtk::Box,
    backups_box: gtk::Box,
    doctor_view: gtk::TextView,

    refresh_btn: gtk::Button,
    new_btn: gtk::Button,
    activate_btn: gtk::Button,
    edit_btn: gtk::Button,
    delete_btn: gtk::Button,

    profiles: RefCell<Vec<Profile>>,
    selected: Cell<usize>,
}

impl App {
    fn new(app: &adw::Application) -> Rc<Self> {
        let window = adw::ApplicationWindow::builder()
            .application(app)
            .title("Dotfiles")
            .default_width(1040)
            .default_height(720)
            .build();

        let header = adw::HeaderBar::new();
        let refresh_btn = icon_button("view-refresh-symbolic", "Actualizar");
        let new_btn = icon_button("list-add-symbolic", "Nuevo perfil");
        header.pack_start(&refresh_btn);
        header.pack_end(&new_btn);

        let toolbar = adw::ToolbarView::new();
        toolbar.add_top_bar(&header);

        // ---------------------------------------------------------- barra lateral
        let sidebar = gtk::Box::new(gtk::Orientation::Vertical, 8);
        sidebar.set_width_request(300);
        sidebar.set_margin_top(12);
        sidebar.set_margin_bottom(12);
        sidebar.set_margin_start(12);
        sidebar.set_margin_end(6);

        let side_title = gtk::Label::new(Some("Perfiles"));
        side_title.set_xalign(0.0);
        side_title.add_css_class("title-4");
        sidebar.append(&side_title);

        let profiles_list = gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::Single)
            .build();
        profiles_list.add_css_class("navigation-sidebar");
        let scroll = gtk::ScrolledWindow::builder()
            .vexpand(true)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .child(&profiles_list)
            .build();
        sidebar.append(&scroll);

        let activate_btn = gtk::Button::with_label("Activar perfil");
        activate_btn.add_css_class("suggested-action");
        activate_btn.set_sensitive(false);
        sidebar.append(&activate_btn);

        let side_actions = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        side_actions.set_homogeneous(true);
        let edit_btn = gtk::Button::with_label("Abrir carpeta");
        edit_btn.set_sensitive(false);
        let delete_btn = gtk::Button::with_label("Borrar");
        delete_btn.add_css_class("destructive-action");
        delete_btn.set_sensitive(false);
        side_actions.append(&edit_btn);
        side_actions.append(&delete_btn);
        sidebar.append(&side_actions);

        // -------------------------------------------------------------- contenido
        let status_box = gtk::Box::new(gtk::Orientation::Vertical, 10);
        status_box.set_margin_top(18);
        status_box.set_margin_bottom(18);
        status_box.set_margin_start(18);
        status_box.set_margin_end(18);

        let files_box = gtk::Box::new(gtk::Orientation::Vertical, 10);
        files_box.set_margin_top(18);
        files_box.set_margin_bottom(18);
        files_box.set_margin_start(18);
        files_box.set_margin_end(18);

        let backups_box = gtk::Box::new(gtk::Orientation::Vertical, 10);
        backups_box.set_margin_top(18);
        backups_box.set_margin_bottom(18);
        backups_box.set_margin_start(18);
        backups_box.set_margin_end(18);

        let doctor_view = gtk::TextView::builder()
            .editable(false)
            .cursor_visible(false)
            .monospace(true)
            .top_margin(12)
            .bottom_margin(12)
            .left_margin(12)
            .right_margin(12)
            .build();
        let doctor_scroll = gtk::ScrolledWindow::builder()
            .vexpand(true)
            .child(&doctor_view)
            .build();

        let notebook = gtk::Notebook::new();
        notebook.set_vexpand(true);
        notebook.append_page(&wrap_scroll(&status_box), Some(&tab_label("Estado")));
        notebook.append_page(&wrap_scroll(&files_box), Some(&tab_label("Archivos")));
        notebook.append_page(&wrap_scroll(&backups_box), Some(&tab_label("Backups")));
        notebook.append_page(&doctor_scroll, Some(&tab_label("Diagnóstico")));

        let paned = gtk::Paned::new(gtk::Orientation::Horizontal);
        paned.set_start_child(Some(&sidebar));
        paned.set_end_child(Some(&notebook));
        paned.set_position(300);
        paned.set_resize_start_child(false);
        paned.set_shrink_start_child(false);

        let toast = adw::ToastOverlay::new();
        toast.set_child(Some(&paned));
        toolbar.set_content(Some(&toast));
        window.set_content(Some(&toolbar));

        Rc::new(Self {
            window,
            manager: Manager::new(),
            toast,
            profiles_list,
            status_box,
            files_box,
            backups_box,
            doctor_view,
            refresh_btn,
            new_btn,
            activate_btn,
            edit_btn,
            delete_btn,
            profiles: RefCell::new(Vec::new()),
            selected: Cell::new(0),
        })
    }

    fn connect(self: &Rc<Self>) {
        let this = self.clone();
        self.refresh_btn.connect_clicked(move |_| {
            this.refresh();
            this.toast.add_toast(adw::Toast::new("Actualizado."));
        });

        let this = self.clone();
        self.new_btn.connect_clicked(move |_| {
            let this2 = this.clone();
            new_profile_dialog(&this.window, move |name, from| {
                let this3 = this2.clone();
                this3.run(move |m| m.new_profile(&name, from.as_deref()));
            });
        });

        let this = self.clone();
        self.profiles_list.connect_row_selected(move |_, row| {
            if let Some(row) = row {
                this.selected.set(row.index().max(0) as usize);
                this.update_selection();
            }
        });

        let this = self.clone();
        self.activate_btn.connect_clicked(move |_| {
            let Some(profile) = this.selected_profile() else {
                return;
            };
            this.run(move |m| m.use_profile(&profile));
        });

        let this = self.clone();
        self.edit_btn.connect_clicked(move |_| {
            let Some(profile) = this.selected_profile() else {
                return;
            };
            let dir = this.manager.paths.profile_dir(&profile);
            let _ = Command::new("xdg-open").arg(dir).spawn();
        });

        let this = self.clone();
        self.delete_btn.connect_clicked(move |_| {
            let Some(profile) = this.selected_profile() else {
                return;
            };
            let this2 = this.clone();
            confirm_dialog(
                &this.window,
                &format!("¿Borrar el perfil «{profile}»?"),
                "El perfil se moverá a la carpeta de backups y podrás recuperarlo con «Restaurar».",
                move || {
                    let p = profile.clone();
                    this2.run(move |m| m.delete_profile(&p, true));
                },
            );
        });
    }

    // ------------------------------------------------------------------ refresco

    fn refresh(self: &Rc<Self>) {
        self.refresh_profiles();
        self.refresh_backups();
        self.refresh_doctor();
        self.update_selection();
    }

    fn refresh_profiles(self: &Rc<Self>) {
        while let Some(child) = self.profiles_list.first_child() {
            self.profiles_list.remove(&child);
        }

        let previous = self.selected_profile();
        let profiles = self.manager.list().unwrap_or_default();
        let selected = previous
            .as_deref()
            .and_then(|name| profiles.iter().position(|p| p.name == name))
            .unwrap_or_else(|| {
                profiles
                    .iter()
                    .position(|p| p.active)
                    .unwrap_or(0)
            });

        for profile in &profiles {
            let row = gtk::ListBoxRow::new();
            let b = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            b.set_margin_top(8);
            b.set_margin_bottom(8);
            b.set_margin_start(8);
            b.set_margin_end(8);

            let dot = gtk::Label::new(Some(if profile.active { "●" } else { "○" }));
            dot.add_css_class(if profile.active { "success" } else { "dim-label" });
            b.append(&dot);

            let text = gtk::Box::new(gtk::Orientation::Vertical, 1);
            text.set_hexpand(true);
            let name = gtk::Label::new(Some(&profile.name));
            name.set_xalign(0.0);
            if profile.active {
                name.add_css_class("bold");
            }
            let desc_text = if profile.description.is_empty() {
                format!("{} entrada(s)", profile.entries)
            } else {
                profile.description.clone()
            };
            let desc = gtk::Label::new(Some(&desc_text));
            desc.set_xalign(0.0);
            desc.add_css_class("dim-label");
            desc.add_css_class("caption");
            desc.set_ellipsize(gtk::pango::EllipsizeMode::End);
            text.append(&name);
            text.append(&desc);
            b.append(&text);

            row.set_child(Some(&b));
            self.profiles_list.append(&row);
        }

        self.profiles.replace(profiles);
        self.selected.set(selected);
        if let Some(row) = self.profiles_list.row_at_index(selected as i32) {
            self.profiles_list.select_row(Some(&row));
        }
        self.update_selection();
    }

    fn refresh_backups(self: &Rc<Self>) {
        clear_box(&self.backups_box);

        let top = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let title = gtk::Label::new(Some("Copias de seguridad"));
        title.set_xalign(0.0);
        title.set_hexpand(true);
        title.add_css_class("title-3");
        top.append(&title);

        let restore_last = gtk::Button::with_label("Restaurar último");
        let prune = gtk::Button::with_label("Limpiar +30 días");
        prune.add_css_class("destructive-action");
        top.append(&restore_last);
        top.append(&prune);
        self.backups_box.append(&top);

        let note = gtk::Label::new(Some(
            "Restaurar devuelve los archivos del backup a $HOME. Se omiten los que no pertenecen al gestor.",
        ));
        note.set_xalign(0.0);
        note.set_wrap(true);
        note.add_css_class("dim-label");
        self.backups_box.append(&note);

        let list = gtk::ListBox::new();
        list.add_css_class("boxed-list");
        list.set_selection_mode(gtk::SelectionMode::None);

        let backups = self.manager.backups().unwrap_or_default();
        if backups.is_empty() {
            let empty = gtk::Label::new(Some("No hay backups todavía."));
            empty.add_css_class("dim-label");
            empty.set_margin_top(18);
            self.backups_box.append(&empty);
        } else {
            for backup in &backups {
                list.append(&backup_row(backup, self.clone()));
            }
            self.backups_box.append(&list);
        }

        let this = self.clone();
        restore_last.connect_clicked(move |_| {
            let this2 = this.clone();
            confirm_dialog(
                &this.window,
                "¿Restaurar el backup más reciente?",
                "Los archivos se devolverán a $HOME; los conflictos ajenos se omiten.",
                move || this2.run(|m| m.undo(None, false, false)),
            );
        });

        let this = self.clone();
        prune.connect_clicked(move |_| {
            let this2 = this.clone();
            confirm_dialog(
                &this.window,
                "¿Borrar los backups con más de 30 días?",
                "Esta acción no se puede deshacer.",
                move || this2.run(|m| m.prune(30, true)),
            );
        });
    }

    fn refresh_doctor(&self) {
        let report = self.manager.doctor();
        let mut text = String::new();
        for check in &report.checks {
            let icon = match check.level {
                CheckLevel::Ok => "✓",
                CheckLevel::Warn => "!",
                CheckLevel::Bad => "✗",
            };
            text.push_str(&format!("{icon}  {}\n", check.message));
        }
        text.push('\n');
        if report.errors == 0 {
            text.push_str("Todo correcto.\n");
        } else {
            text.push_str(&format!("{} problema(s) detectado(s).\n", report.errors));
        }
        self.doctor_view.buffer().set_text(&text);
    }

    fn update_selection(self: &Rc<Self>) {
        let profiles = self.profiles.borrow();
        let Some(profile) = profiles.get(self.selected.get()) else {
            self.activate_btn.set_sensitive(false);
            self.edit_btn.set_sensitive(false);
            self.delete_btn.set_sensitive(false);
            self.render_no_profile();
            return;
        };

        self.activate_btn.set_sensitive(!profile.active);
        self.activate_btn
            .set_label(if profile.active { "Perfil activo" } else { "Activar perfil" });
        self.edit_btn.set_sensitive(true);
        self.delete_btn.set_sensitive(!profile.active);
        self.render_profile(profile);
    }

    fn render_no_profile(&self) {
        clear_box(&self.status_box);
        clear_box(&self.files_box);
        let msg = gtk::Label::new(Some("No hay perfiles. Crea uno con el botón +."));
        msg.add_css_class("dim-label");
        self.status_box.append(&msg);
    }

    fn render_profile(self: &Rc<Self>, profile: &Profile) {
        self.render_status(profile);
        self.render_files(profile);
    }

    fn render_status(self: &Rc<Self>, profile: &Profile) {
        clear_box(&self.status_box);

        let title = gtk::Label::new(Some(&profile.name));
        title.set_xalign(0.0);
        title.add_css_class("title-2");
        self.status_box.append(&title);

        if !profile.description.is_empty() {
            let desc = gtk::Label::new(Some(&profile.description));
            desc.set_xalign(0.0);
            desc.set_wrap(true);
            desc.add_css_class("dim-label");
            self.status_box.append(&desc);
        }

        if !profile.active {
            let banner = gtk::Label::new(Some(
                "Este perfil no está activo. Actívalo para ver y reparar sus enlaces.",
            ));
            banner.set_xalign(0.0);
            banner.set_wrap(true);
            banner.add_css_class("accent");
            banner.set_margin_top(8);
            self.status_box.append(&banner);
            return;
        }

        let report = match self.manager.status() {
            Ok(r) => r,
            Err(e) => {
                let l = gtk::Label::new(Some(&format!("No se pudo leer el estado: {e:#}")));
                l.add_css_class("error");
                l.set_xalign(0.0);
                self.status_box.append(&l);
                return;
            }
        };

        let summary = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        let ok = gtk::Label::new(None);
        ok.set_markup(&format!(
            "<span size='x-large' weight='bold'>{}</span> correctos",
            report.ok
        ));
        let bad = gtk::Label::new(None);
        bad.set_markup(&format!(
            "<span size='x-large' weight='bold' color='#e01b24'>{}</span> incidencias",
            report.bad
        ));
        summary.append(&ok);
        summary.append(&bad);
        let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        spacer.set_hexpand(true);
        summary.append(&spacer);

        let repair = gtk::Button::with_label(if report.bad > 0 {
            "Reparar enlaces"
        } else {
            "Revisar de nuevo"
        });
        repair.add_css_class("suggested-action");
        let this = self.clone();
        let is_active = profile.active;
        repair.connect_clicked(move |_| {
            if is_active {
                this.run(|m| m.link());
            }
        });
        summary.append(&repair);
        self.status_box.append(&summary);

        if report.bad > 0 {
            let hint = gtk::Label::new(Some(
                "Reparar vuelve a crear los enlaces del perfil activo. Los conflictos ajenos se respaldan.",
            ));
            hint.set_xalign(0.0);
            hint.set_wrap(true);
            hint.add_css_class("dim-label");
            self.status_box.append(&hint);
        }

        let list = gtk::ListBox::new();
        list.add_css_class("boxed-list");
        list.set_selection_mode(gtk::SelectionMode::None);
        for entry in &report.entries {
            if entry.kind == StatusKind::Ok {
                continue;
            }
            list.append(&status_row(&entry.rel, entry.kind));
        }
        if list.first_child().is_none() {
            let ok = gtk::Label::new(Some("Todos los enlaces están correctos."));
            ok.add_css_class("success");
            ok.set_xalign(0.0);
            ok.set_margin_top(12);
            self.status_box.append(&ok);
        } else {
            self.status_box.append(&list);
        }
    }

    fn render_files(self: &Rc<Self>, profile: &Profile) {
        clear_box(&self.files_box);

        let title = gtk::Label::new(Some("Archivos gestionados"));
        title.set_xalign(0.0);
        title.add_css_class("title-3");
        self.files_box.append(&title);

        let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let add = gtk::Button::with_label("Adoptar ruta…");
        add.add_css_class("suggested-action");
        let unlink = gtk::Button::with_label("Quitar todos los enlaces");
        unlink.add_css_class("destructive-action");
        actions.append(&add);
        actions.append(&unlink);
        self.files_box.append(&actions);

        let this = self.clone();
        let pname = profile.name.clone();
        add.connect_clicked(move |_| {
            let this2 = this.clone();
            let pname2 = pname.clone();
            add_dialog(&this.window, move |path, split| {
                let this3 = this2.clone();
                let p3 = pname2.clone();
                this3.run(move |m| m.add(&[path.clone()], Some(&p3), split));
            });
        });

        let this = self.clone();
        let active = profile.active;
        unlink.set_sensitive(active);
        unlink.connect_clicked(move |_| {
            let this2 = this.clone();
            confirm_dialog(
                &this.window,
                "¿Quitar todos los enlaces del gestor?",
                "Los archivos seguirán en el repo; solo se eliminan los enlaces de $HOME.",
                move || this2.run(|m| m.unlink(true)),
            );
        });

        if !profile.active {
            let l = gtk::Label::new(Some(
                "Activa el perfil para ver sus enlaces. Aun así puedes adoptar rutas nuevas en él.",
            ));
            l.set_xalign(0.0);
            l.set_wrap(true);
            l.add_css_class("dim-label");
            self.files_box.append(&l);
            return;
        }

        let report = self.manager.links_report();
        let list = gtk::ListBox::new();
        list.add_css_class("boxed-list");
        list.set_selection_mode(gtk::SelectionMode::None);
        for link in &report.links {
            list.append(&link_row(
                &link.path.to_string_lossy(),
                link.target.as_ref().map(|t| t.to_string_lossy().to_string()),
                link.ok,
            ));
        }
        if list.first_child().is_none() {
            let empty = gtk::Label::new(Some("No hay enlaces registrados."));
            empty.add_css_class("dim-label");
            empty.set_margin_top(12);
            self.files_box.append(&empty);
        } else {
            self.files_box.append(&list);
        }
    }

    // ------------------------------------------------------------------ acciones

    fn selected_profile(&self) -> Option<String> {
        self.profiles
            .borrow()
            .get(self.selected.get())
            .map(|p| p.name.clone())
    }

    fn run<F>(self: &Rc<Self>, op: F)
    where
        F: FnOnce(&Manager) -> anyhow::Result<Vec<String>>,
    {
        match op(&self.manager) {
            Ok(logs) => {
                let msg = logs
                    .iter()
                    .rev()
                    .find(|l| !l.trim().is_empty() && !l.starts_with("aviso:"))
                    .cloned()
                    .unwrap_or_else(|| "Hecho.".to_string());
                self.toast.add_toast(adw::Toast::new(&msg));
            }
            Err(e) => {
                self.toast
                    .add_toast(adw::Toast::new(&format!("Error: {e:#}")));
            }
        }
        self.refresh();
    }
}

// ------------------------------------------------------------------- widgets

fn icon_button(icon: &str, tooltip: &str) -> gtk::Button {
    let b = gtk::Button::from_icon_name(icon);
    b.set_tooltip_text(Some(tooltip));
    b
}

fn tab_label(text: &str) -> gtk::Label {
    gtk::Label::new(Some(text))
}

fn wrap_scroll(child: &impl IsA<gtk::Widget>) -> gtk::ScrolledWindow {
    gtk::ScrolledWindow::builder()
        .vexpand(true)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(child)
        .build()
}

fn clear_box(b: &gtk::Box) {
    while let Some(child) = b.first_child() {
        b.remove(&child);
    }
}

fn status_row(rel: &str, kind: StatusKind) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    let b = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    b.set_margin_top(8);
    b.set_margin_bottom(8);
    b.set_margin_start(10);
    b.set_margin_end(10);

    let (icon, class, note) = match kind {
        StatusKind::Ok => ("✓", "success", ""),
        StatusKind::Conflict => (
            "✗",
            "error",
            "conflicto: existe y no enlaza al repo",
        ),
        StatusKind::Missing => ("!", "warning", "falta enlace"),
    };
    let icon = gtk::Label::new(Some(icon));
    icon.add_css_class(class);
    b.append(&icon);

    let text = gtk::Box::new(gtk::Orientation::Vertical, 1);
    text.set_hexpand(true);
    let name = gtk::Label::new(Some(rel));
    name.set_xalign(0.0);
    name.set_ellipsize(gtk::pango::EllipsizeMode::End);
    text.append(&name);
    if !note.is_empty() {
        let n = gtk::Label::new(Some(note));
        n.set_xalign(0.0);
        n.add_css_class("dim-label");
        n.add_css_class("caption");
        text.append(&n);
    }
    b.append(&text);
    row.set_child(Some(&b));
    row
}

fn link_row(path: &str, target: Option<String>, ok: bool) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    let b = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    b.set_margin_top(8);
    b.set_margin_bottom(8);
    b.set_margin_start(10);
    b.set_margin_end(10);

    let icon = gtk::Label::new(Some(if ok { "✓" } else { "!" }));
    icon.add_css_class(if ok { "success" } else { "warning" });
    b.append(&icon);

    let text = gtk::Box::new(gtk::Orientation::Vertical, 1);
    text.set_hexpand(true);
    let name = gtk::Label::new(Some(path));
    name.set_xalign(0.0);
    name.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
    text.append(&name);
    if let Some(t) = target {
        let t = gtk::Label::new(Some(&t));
        t.set_xalign(0.0);
        t.add_css_class("dim-label");
        t.add_css_class("caption");
        t.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
        text.append(&t);
    }
    b.append(&text);
    row.set_child(Some(&b));
    row
}

fn backup_row(backup: &Backup, ui: Rc<App>) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    let b = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    b.set_margin_top(8);
    b.set_margin_bottom(8);
    b.set_margin_start(10);
    b.set_margin_end(10);

    let text = gtk::Box::new(gtk::Orientation::Vertical, 1);
    text.set_hexpand(true);
    let name = gtk::Label::new(Some(&backup.name));
    name.set_xalign(0.0);
    text.append(&name);

    let when = backup
        .modified
        .map(|m| {
            let dt: chrono::DateTime<chrono::Local> = m.into();
            dt.format("%Y-%m-%d %H:%M").to_string()
        })
        .unwrap_or_else(|| "fecha desconocida".to_string());
    let sub = gtk::Label::new(Some(&format!(
        "{}  ·  {}",
        when,
        human_size(backup.size)
    )));
    sub.set_xalign(0.0);
    sub.add_css_class("dim-label");
    sub.add_css_class("caption");
    text.append(&sub);
    b.append(&text);

    let restore = gtk::Button::with_label("Restaurar");
    let name = backup.name.clone();
    restore.connect_clicked(move |_| {
        let n = name.clone();
        let ui2 = ui.clone();
        confirm_dialog(
            &ui.window,
            "¿Restaurar este backup?",
            "Los archivos se devolverán a $HOME; los conflictos ajenos se omiten.",
            move || {
                let n2 = n.clone();
                ui2.run(move |m| m.undo(Some(&n2), false, false));
            },
        );
    });
    b.append(&restore);
    row.set_child(Some(&b));
    row
}

fn confirm_dialog<F>(parent: &adw::ApplicationWindow, title: &str, body: &str, on_yes: F)
where
    F: FnOnce() + 'static,
{
    let dialog = gtk::MessageDialog::builder()
        .transient_for(parent)
        .modal(true)
        .message_type(gtk::MessageType::Question)
        .buttons(gtk::ButtonsType::YesNo)
        .text(title)
        .secondary_text(body)
        .build();
    let on_yes = std::cell::RefCell::new(Some(on_yes));
    dialog.connect_response(move |dialog, response| {
        dialog.close();
        if response == gtk::ResponseType::Yes {
            if let Some(f) = on_yes.borrow_mut().take() {
                f();
            }
        }
    });
    dialog.present();
}

fn new_profile_dialog<F>(parent: &adw::ApplicationWindow, on_ok: F)
where
    F: Fn(String, Option<String>) + 'static,
{
    let dialog = gtk::Dialog::builder()
        .transient_for(parent)
        .modal(true)
        .title("Nuevo perfil")
        .build();
    dialog.add_button("Cancelar", gtk::ResponseType::Cancel);
    dialog.add_button("Crear", gtk::ResponseType::Ok);
    dialog.set_default_response(gtk::ResponseType::Ok);

    let area = dialog.content_area();
    area.set_spacing(10);
    area.set_margin_top(12);
    area.set_margin_bottom(12);
    area.set_margin_start(12);
    area.set_margin_end(12);

    let name_label = gtk::Label::new(Some("Nombre del perfil:"));
    name_label.set_xalign(0.0);
    area.append(&name_label);

    let name_entry = gtk::Entry::new();
    name_entry.set_placeholder_text(Some("Ej.: portatil"));
    name_entry.set_activates_default(true);
    area.append(&name_entry);

    let from_label = gtk::Label::new(Some("Copiar desde (opcional):"));
    from_label.set_xalign(0.0);
    area.append(&from_label);

    let from_entry = gtk::Entry::new();
    from_entry.set_placeholder_text(Some("Nombre de perfil existente"));
    area.append(&from_entry);

    dialog.connect_response(move |dialog, response| {
        let name = name_entry.text().to_string();
        let from = from_entry.text().trim().to_string();
        dialog.close();
        if response == gtk::ResponseType::Ok && !name.trim().is_empty() {
            on_ok(name.trim().to_string(), if from.is_empty() { None } else { Some(from) });
        }
    });
    dialog.present();
}

fn add_dialog<F>(parent: &adw::ApplicationWindow, on_ok: F)
where
    F: Fn(String, bool) + 'static,
{
    let dialog = gtk::Dialog::builder()
        .transient_for(parent)
        .modal(true)
        .title("Adoptar ruta")
        .build();
    dialog.add_button("Cancelar", gtk::ResponseType::Cancel);
    dialog.add_button("Adoptar", gtk::ResponseType::Ok);
    dialog.set_default_response(gtk::ResponseType::Ok);

    let area = dialog.content_area();
    area.set_spacing(10);
    area.set_margin_top(12);
    area.set_margin_bottom(12);
    area.set_margin_start(12);
    area.set_margin_end(12);

    let label = gtk::Label::new(Some("Ruta dentro de $HOME (relativa o absoluta):"));
    label.set_xalign(0.0);
    area.append(&label);

    let entry = gtk::Entry::new();
    entry.set_placeholder_text(Some("Ej.: .config/kitty o ~/.bashrc"));
    entry.set_activates_default(true);
    area.append(&entry);

    let split = gtk::CheckButton::with_label("Enlazar el directorio archivo por archivo");
    area.append(&split);

    let hint = gtk::Label::new(Some(
        "Los archivos se mueven al repo y se enlazan de vuelta. Si ya existe un conflicto, se respalda.",
    ));
    hint.set_xalign(0.0);
    hint.set_wrap(true);
    hint.add_css_class("dim-label");
    hint.add_css_class("caption");
    area.append(&hint);

    dialog.connect_response(move |dialog, response| {
        let text = entry.text().to_string();
        let split = split.is_active();
        dialog.close();
        if response == gtk::ResponseType::Ok && !text.trim().is_empty() {
            on_ok(text.trim().to_string(), split);
        }
    });
    dialog.present();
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
        format!("{bytes}B")
    } else {
        format!("{v:.1}{}", UNITS[i])
    }
}
