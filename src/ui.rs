use crate::{
    appearance::Theme,
    i18n::{Language, Message},
};
use crate::{
    inventory_worker::{Command, Worker},
    model::{self, Backup, Entry, Inventory, Operation, Source, Status},
    settings::{self, Settings},
    updater,
};
use anyhow::Result;
use egui::{Color32, RichText, Stroke, Vec2};
use rust_auto_updator::{Controller, State};
use std::path::PathBuf;
mod launch;
mod list;

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Startup,
    Tasks,
    Services,
    History,
    Settings,
}
pub struct Desktop {
    page: Page,
    query: String,
    filter: u8,
    inventory: Inventory,
    backups: Vec<Backup>,
    selected: Option<String>,
    settings: Settings,
    updates: Controller,
    worker: Option<Worker>,
    busy: bool,
    splash: Option<launch::Splash>,
    drew_splash: bool,
    brand: egui::TextureHandle,
    message: Option<(bool, Message)>,
    preview: bool,
    exit: bool,
    closing: bool,
    pending_install: bool,
    confirm: Option<(Entry, Operation)>,
    add_open: bool,
    add_name: String,
    add_path: String,
    export_message: Option<Message>,
    icons: crate::icons::ApplicationIcons,
    warnings_open: bool,
    list_metrics: list::ListMetrics,
}
impl Desktop {
    fn construct(
        ctx: &egui::Context,
        preview: bool,
        worker: Option<Worker>,
        motion: bool,
        loaded: Result<Settings>,
    ) -> Self {
        let message = loaded.as_ref().err().map(|e| {
            (
                true,
                Message::formatted(
                    "Settings could not be loaded. Defaults are in use. {error}",
                    &[("error", e.to_string())],
                ),
            )
        });
        let mut result = Self {
            page: Page::Startup,
            query: String::new(),
            filter: 0,
            inventory: Inventory::default(),
            backups: vec![],
            selected: None,
            settings: loaded.unwrap_or_default(),
            updates: updater::start(ctx.clone(), preview),
            worker,
            busy: false,
            splash: None,
            drew_splash: false,
            brand: crate::branding::load_mark(ctx),
            message,
            preview,
            exit: false,
            closing: false,
            pending_install: false,
            confirm: None,
            add_open: false,
            add_name: String::new(),
            add_path: String::new(),
            export_message: None,
            icons: crate::icons::ApplicationIcons::new(ctx.clone(), preview),
            warnings_open: false,
            list_metrics: list::ListMetrics::default(),
        };
        theme(ctx, result.settings.theme);
        load_fonts(ctx);
        if preview {
            result.inventory.entries = model::screen_fixtures();
        } else {
            result.send(Command::Scan);
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(6));
                ctx.request_repaint();
            });
        }
        if result.settings.show_splash_on_launch && motion {
            result.splash = Some(launch::Splash::live());
        }
        result
    }
    pub fn new(ctx: &egui::Context, sample_entries: bool) -> Self {
        let wake = ctx.clone();
        let mut result = Self::construct(
            ctx,
            sample_entries,
            (!sample_entries).then(|| Worker::start(move || wake.request_repaint())),
            launch::system_motion(),
            settings::load(),
        );
        if sample_entries {
            result.icons.preview(ctx, &result.inventory.entries);
        }
        result
    }
    pub fn preview(ctx: &egui::Context, screen: &str) -> Result<Self> {
        let mut result = Self::construct(ctx, true, None, false, Ok(Settings::default()));
        match screen {
            "splash-opening" => result.splash = Some(launch::Splash::frozen(640.)),
            "splash" => result.splash = Some(launch::Splash::frozen(900.)),
            "splash-handoff" => result.splash = Some(launch::Splash::frozen(1540.)),
            "selected"=>result.selected=Some("screen-1".into()),
            "many"=>{
                let template=result.inventory.entries.clone();
                result.inventory.entries=(0..500).map(|index|{let mut entry=template[index%template.len()].clone();entry.id=format!("large-{index}");entry.name=format!("{} — {}",entry.name,index+1);entry}).collect();
            },
            "settings" => result.page=Page::Settings,
            "empty" => {result.inventory.entries.clear();result.selected=None;},
            "error" => result.message=Some((true,"Some all-user startup locations could not be read. Run as administrator to review protected items.".into())),
            "history" => {
                result.page=Page::History;
                result.backups.push(Backup {
                    id:"preview".into(),timestamp:1793500000,operation:Operation::Disable,
                    entry:model::fixtures()[2].clone(),status:Status::Applied,post_source:None,
                });
            }
            _ => {}
        }
        if matches!(result.page, Page::Startup | Page::Tasks | Page::Services) {
            result.icons.preview(ctx, &result.inventory.entries);
        }
        Ok(result)
    }
    pub fn preview_preferences(
        &mut self,
        ctx: &egui::Context,
        language: Language,
        selected: Theme,
    ) {
        assert!(
            self.preview,
            "Capture preferences require an isolated preview"
        );
        self.settings.language = language;
        self.settings.theme = selected;
        theme(ctx, selected);
    }
    pub fn start_preview_splash(&mut self) {
        assert!(
            self.preview,
            "Launch diagnostics require an isolated preview"
        );
        self.splash = Some(launch::Splash::live());
    }
    #[cfg(test)]
    pub fn showing_splash(&self) -> bool {
        self.splash.is_some()
    }
    pub fn drew_splash(&self) -> bool {
        self.drew_splash
    }
    pub fn appearance(&self) -> Theme {
        self.settings.theme
    }
    pub fn present_splash(&mut self, time: f64) {
        if let Some(splash) = &mut self.splash {
            splash.presented(time);
        }
    }
    pub fn diagnostic_settings(&mut self) {
        if self.preview {
            self.page = Page::Settings;
        }
    }
    pub fn exit_requested(&self) -> bool {
        self.exit
    }
    pub(crate) fn shutting_down(&self) -> bool {
        self.closing || self.pending_install || self.exit
    }
    pub fn request_close(&mut self) -> bool {
        if self.busy {
            self.closing = true;
            self.message = Some((
                false,
                "Finishing the current operation before closing…".into(),
            ));
            false
        } else {
            true
        }
    }
    fn send(&mut self, command: Command) {
        if self.closing || self.pending_install {
            return;
        }
        if self.preview {
            self.message = Some((
                false,
                "Demo mode: startup entries are examples and actions are disabled.".into(),
            ));
            return;
        }
        if self.busy {
            return;
        }
        match self.worker.as_ref().map(|worker| worker.send(command)) {
            Some(Ok(())) => {
                self.busy = true;
                self.message = None;
            }
            _ => {
                self.message = Some((
                    true,
                    "The worker stopped. Reopen the application to continue.".into(),
                ))
            }
        }
    }
    pub fn receive_background(&mut self, ctx: &egui::Context) -> bool {
        let mut changed = false;
        if let Some(worker) = &self.worker {
            while let Ok(response) = worker.try_response() {
                self.busy = false;
                changed = true;
                self.message = match response.result {
                    Ok(()) if response.mutated => {
                        Some((false, "Change saved. Undo is available in History.".into()))
                    }
                    Ok(()) => None,
                    Err(error) => Some((
                        true,
                        Message::formatted(
                            "Operation failed: {error}",
                            &[("error", error.to_string())],
                        ),
                    )),
                };
                match response.inventory {
                    Ok(inventory) => {
                        self.icons.request(&inventory.entries);
                        self.inventory = inventory;
                    }
                    Err(error) => {
                        self.message = Some((
                            true,
                            Message::formatted(
                                "Operation failed: {error}",
                                &[("error", error.to_string())],
                            ),
                        ))
                    }
                }
                match response.backups {
                    Ok(backups) => self.backups = backups,
                    Err(error) => {
                        self.message = Some((
                            true,
                            Message::formatted(
                                "Operation failed: {error}",
                                &[("error", error.to_string())],
                            ),
                        ))
                    }
                }
            }
        }
        changed |= self.icons.receive(ctx);
        let before = update_text(&self.updates, self.settings.language);
        let result = self.updates.poll(self.settings.check_on_startup);
        if update_text(&self.updates, self.settings.language) != before {
            changed = true;
        }
        if result.ready_to_install {
            self.pending_install = true;
        }
        if self.pending_install && !self.busy {
            self.pending_install = false;
            match settings::save(&self.settings).and_then(|_| updater::install(&mut self.updates)) {
                Ok(()) => self.exit = true,
                Err(error) => self.updates.installation_failed(error.to_string()),
            }
        }
        if self.closing && !self.busy {
            self.exit = true;
        }
        changed
    }
    pub fn capture_metrics(&self) -> serde_json::Value {
        serde_json::json!({"list":self.list_metrics,"resolved_native_icons":self.icons.resolved_count()})
    }
    pub fn update(&mut self, ctx: &egui::Context) {
        self.drew_splash = false;
        if self.exit {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        let language = self.settings.language;
        let colors = self.settings.theme.colors();
        let now = ctx.input(|input| input.time);
        // A click or a key runs the ending of the intro at once.
        if let Some(splash) = &mut self.splash
            && ctx.input_mut(|input| {
                input.consume_key(egui::Modifiers::NONE, egui::Key::Escape)
                    || input.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                    || input.consume_key(egui::Modifiers::NONE, egui::Key::Space)
                    || input.pointer.any_pressed()
            })
        {
            splash.dismiss(now);
        }
        let intro = self.splash.as_ref().and_then(|splash| splash.frame(ctx));
        if intro.is_none() {
            self.splash = None;
        }
        let placement =
            intro.and_then(|frame| frame.content(ctx.content_rect(), ctx.pixels_per_point()));
        ctx.set_transform_layer(
            egui::LayerId::background(),
            placement.unwrap_or(egui::emath::TSTransform::IDENTITY),
        );
        if let Some(frame) = intro
            && placement.is_none()
        {
            // The interface stays hidden until the intro's iris opens onto it.
            self.show_splash(ctx, frame);
            return;
        }
        // Only the part of the interface inside the iris is drawn while it opens.
        let covered = intro.map(|frame| {
            let shown = frame
                .opening(ctx.content_rect(), ctx.pixels_per_point())
                .unwrap_or(egui::Rect::NOTHING);
            placement.map_or(shown, |placement| placement.inverse() * shown)
        });
        egui::TopBottomPanel::top("navigation")
            .frame(
                egui::Frame::new()
                    .fill(colors.panel)
                    .inner_margin(egui::Margin::symmetric(12, 6)),
            )
            .show(ctx, |ui| {
                if let Some(shown) = covered {
                    quiet(ui, shown);
                }
                let previous = self.page;
                ui.horizontal(|ui| {
                    ui.image((self.brand.id(), Vec2::splat(27.)));
                    ui.separator();
                    for (page, label) in [
                        (Page::Startup, language.text("Startup apps")),
                        (Page::Tasks, language.text("Scheduled tasks")),
                        (Page::Services, language.text("Services")),
                    ] {
                        ui.selectable_value(&mut self.page, page, label);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.selectable_value(
                            &mut self.page,
                            Page::Settings,
                            language.text("Settings"),
                        );
                        ui.selectable_value(
                            &mut self.page,
                            Page::History,
                            language.text("History"),
                        );
                        if self.updates.update_available()
                            && ui.link(language.text("Update available")).clicked()
                        {
                            self.page = Page::Settings;
                        }
                    });
                });
                if previous != self.page {
                    self.query.clear();
                    self.selected = None;
                    self.splash = None;
                }
            });
        self.details_panel(ctx);
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(colors.bg)
                    .inner_margin(egui::Margin::symmetric(16, 10)),
            )
            .show(ctx, |ui| {
                if let Some(shown) = covered {
                    quiet(ui, shown);
                }
                match self.page {
                    Page::Settings => {
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| self.settings_ui(ui));
                    }
                    Page::History => self.history_ui(ui),
                    _ => self.entries_ui(ui),
                }
            });
        if self.warnings_open {
            egui::Window::new(language.text("Startup locations"))
                .open(&mut self.warnings_open)
                .default_width(540.)
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(300.)
                        .show(ui, |ui| {
                            ui.label(language.text("Some all-user startup locations could not be read. Run as administrator to review protected items."));
                            ui.add_space(10.);
                            for warning in &self.inventory.warnings { ui.label(warning); }
                        });
                });
        }
        if let Some((entry, operation)) = self.confirm.clone() {
            egui::Window::new(if operation==Operation::Delete{language.text("Remove startup entry?")}else{language.text("Change system startup?")}).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER,Vec2::ZERO).default_width(430.).show(ctx,|ui|{
            ui.label(RichText::new(&entry.name).strong());ui.add_space(8.);
            ui.label(if operation==Operation::Delete{language.text("A backup is saved first. Removing this entry stops it from starting automatically; it does not uninstall the application.")}else{language.text("Changing a service or system task can affect Windows features, connectivity, or security software. Review its command and purpose before continuing.")});ui.add_space(16.);
            ui.horizontal(|ui|{if ui.button(language.text("Cancel")).clicked(){self.confirm=None;}
                if ui.button(if operation==Operation::Delete{language.text("Back up and remove")}else{language.text("Save backup and continue")}).clicked(){self.confirm=None;self.send(Command::Change(Box::new(entry.clone()),operation));}});
        });
        }
        if self.add_open {
            egui::Window::new(language.text("Add a startup app"))
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .default_width(460.)
                .show(ctx, |ui| {
                    ui.label(
                        language.text("Start an application when you sign in to this account."),
                    );
                    ui.add_space(12.);
                    ui.label(language.text("Name"));
                    ui.text_edit_singleline(&mut self.add_name);
                    ui.label(language.text("Full executable path"));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.add_path)
                            .desired_width(f32::INFINITY)
                            .hint_text("C:\\Program Files\\App\\App.exe"),
                    );
                    if ui
                        .add_enabled(!self.preview, egui::Button::new(language.text("Browse…")))
                        .clicked()
                    {
                        match browse_executable(language) {
                            Ok(Some(path)) => {
                                self.add_path = path.to_string_lossy().into();
                                if self.add_name.trim().is_empty() {
                                    self.add_name = path
                                        .file_stem()
                                        .unwrap_or_default()
                                        .to_string_lossy()
                                        .into();
                                }
                            }
                            Ok(None) => {}
                            Err(error) => {
                                self.message = Some((
                                    true,
                                    Message::formatted(
                                        "Operation failed: {error}",
                                        &[("error", error.to_string())],
                                    ),
                                ))
                            }
                        }
                    }
                    ui.add_space(12.);
                    ui.horizontal(|ui| {
                        if ui.button(language.text("Cancel")).clicked() {
                            self.add_open = false;
                        }
                        if ui.button(language.text("Add app")).clicked() {
                            self.add_open = false;
                            self.send(Command::Add(
                                self.add_name.clone(),
                                PathBuf::from(self.add_path.trim()),
                            ));
                        }
                    });
                });
        }
        if let Some(frame) = intro {
            self.show_splash(ctx, frame);
        }
    }

    fn show_splash(&mut self, ctx: &egui::Context, frame: launch::Frame) {
        if let Some(splash) = &mut self.splash {
            splash.show(ctx, frame, self.settings.language, self.settings.theme);
            self.drew_splash = true;
        }
    }

    fn heading(ui: &mut egui::Ui, title: &str, subtitle: &str) {
        let colors = if ui.visuals().dark_mode {
            Theme::Dark
        } else {
            Theme::Light
        }
        .colors();
        ui.label(RichText::new(title).size(19.).strong());
        ui.label(RichText::new(subtitle).size(12.).color(colors.muted));
        ui.add_space(10.);
    }
    fn history_ui(&mut self, ui: &mut egui::Ui) {
        let language = self.settings.language;
        let colors = self.settings.theme.colors();
        Self::heading(
            ui,
            language.text("History & recovery"),
            language.text("Every change keeps its original data. Restore when you need it."),
        );
        ui.label(
            RichText::new(language.text(
                "Backups stay on this computer. Restore never replaces an existing startup entry.",
            ))
            .color(colors.muted),
        );
        ui.add_space(20.);
        self.message_ui(ui);
        let backups = self.backups.clone();
        egui::ScrollArea::vertical().show(ui,|ui|{
            if backups.is_empty(){ui.add_space(40.);ui.label(RichText::new(language.text("No changes yet")).size(20.));ui.label(language.text("Your backups will appear here after you change a startup item."));}
            for backup in backups{egui::Frame::new().fill(colors.panel).corner_radius(8).inner_margin(16).show(ui,|ui|{ui.horizontal(|ui|{ui.vertical(|ui|{ui.label(RichText::new(&backup.entry.name).strong());ui.label(RichText::new(format!("{}  ·  {}  ·  {}",language.text(match backup.operation { Operation::Add => "Add", Operation::Disable => "Disable", Operation::Enable => "Enable", Operation::Delete => "Delete" }),language.text(backup.entry.source_name()),format_time(backup.timestamp))).size(12.).color(colors.muted));ui.label(RichText::new(match &backup.status{Status::Prepared=>language.text("Interrupted change — inspect the original location before recovery").into(),Status::Applied=>language.text("Backup available").into(),Status::Restored=>language.text("Restored").into(),Status::Failed(e)=>language.format("Action failed: {error}", &[("error",e.clone())])}).size(12.).color(if matches!(backup.status,Status::Failed(_)|Status::Prepared){colors.danger}else{colors.muted}));});ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{if ui.add_enabled(!self.busy&&backup.status==Status::Applied,egui::Button::new(language.text("Restore"))).clicked(){self.send(Command::Restore(backup.id.clone()));}});});});ui.add_space(10.);}
        });
    }
    fn save_preferences(&mut self) {
        if !self.preview
            && let Err(error) = settings::save(&self.settings)
        {
            self.message = Some((
                true,
                Message::formatted(
                    "Settings could not be saved: {error}",
                    &[("error", error.to_string())],
                ),
            ));
        }
    }
    fn settings_ui(&mut self, ui: &mut egui::Ui) {
        let language = self.settings.language;
        let colors = self.settings.theme.colors();
        Self::heading(
            ui,
            language.text("Settings"),
            language.text("A small utility, with updates on your terms."),
        );
        ui.label(
            RichText::new(language.text("Appearance"))
                .size(19.)
                .strong(),
        );
        let previous = (self.settings.language, self.settings.theme);
        egui::Grid::new("appearance-preferences")
            .spacing([20., 10.])
            .show(ui, |ui| {
                ui.label(language.text("Language"));
                egui::ComboBox::from_id_salt("language")
                    .selected_text(self.settings.language.name())
                    .show_ui(ui, |ui| {
                        for option in Language::ALL {
                            ui.selectable_value(&mut self.settings.language, option, option.name());
                        }
                    });
                ui.end_row();
                ui.label(language.text("Theme"));
                ui.horizontal(|ui| {
                    ui.selectable_value(
                        &mut self.settings.theme,
                        Theme::Light,
                        language.text("Light"),
                    );
                    ui.selectable_value(
                        &mut self.settings.theme,
                        Theme::Dark,
                        language.text("Dark"),
                    );
                });
                ui.end_row();
            });
        ui.label(
            RichText::new(language.text("Changes apply immediately and are saved automatically."))
                .size(12.)
                .color(colors.muted),
        );
        if previous != (self.settings.language, self.settings.theme) {
            theme(ui.ctx(), self.settings.theme);
            ui.ctx().request_repaint();
            self.save_preferences();
        }
        ui.add_space(8.);
        if ui
            .checkbox(
                &mut self.settings.show_splash_on_launch,
                language.text("Show splash screen on launch"),
            )
            .changed()
        {
            if !self.settings.show_splash_on_launch {
                self.splash = None;
            }
            self.save_preferences();
        }
        ui.add_space(24.);
        egui::Frame::new()
            .fill(colors.panel)
            .stroke(Stroke::new(1.0_f32, colors.border))
            .corner_radius(10)
            .inner_margin(24)
            .show(ui, |ui| {
                ui.label(RichText::new(language.text("Updates")).size(20.).strong());
                ui.add_space(8.);
                ui.label(language.format(
                    "Startup Manager  ·  Installed version {version}",
                    &[("version", crate::VERSION.into())],
                ));
                ui.add_space(18.);
                if ui
                    .checkbox(
                        &mut self.settings.check_on_startup,
                        language.text("Check for updates on startup"),
                    )
                    .changed()
                {
                    self.save_preferences();
                }
                ui.label(
                    RichText::new(language.text(
                        "Checks run in the background. Downloads start only when you choose.",
                    ))
                    .size(12.)
                    .color(colors.muted),
                );
                ui.add_space(20.);
                ui.label(RichText::new(update_text(&self.updates, language)).color(
                    if matches!(self.updates.state(), State::Error(_)) {
                        colors.danger
                    } else {
                        colors.text
                    },
                ));
                ui.add_space(12.);
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            self.updates.enabled() && !self.updates.state().busy(),
                            egui::Button::new(language.text("Check for updates")),
                        )
                        .clicked()
                    {
                        self.updates.check();
                    }
                    if self.updates.update_available()
                        && ui.button(language.text("Download and install")).clicked()
                    {
                        self.updates.download_available();
                    }
                });
                if let State::Downloading { received, total } = self.updates.state() {
                    let ratio = if *total > 0 {
                        *received as f32 / *total as f32
                    } else {
                        0.
                    };
                    ui.add(egui::ProgressBar::new(ratio).show_percentage());
                }
                if let State::Available(release) = self.updates.state() {
                    ui.add_space(12.);
                    egui::ScrollArea::vertical()
                        .max_height(140.)
                        .show(ui, |ui| {
                            ui.label(&release.notes);
                        });
                }
            });
        ui.add_space(24.);
        ui.label(
            RichText::new(language.text("Backups & data"))
                .size(19.)
                .strong(),
        );
        ui.add_space(8.);
        ui.label(language.text(
            "Settings and recovery backups are stored in your local application data folder.",
        ));
        let data_path = if self.preview {
            PathBuf::from("C:\\Users\\Alex\\AppData\\Local\\StartupManager")
        } else {
            settings::directory()
        };
        ui.label(
            RichText::new(data_path.to_string_lossy())
                .size(12.)
                .monospace()
                .color(colors.muted),
        );
        ui.add_space(12.);
        if ui.button(language.text("Export startup report")).clicked() {
            if self.preview {
                self.export_message = Some("Export is disabled in demo mode.".into());
            } else {
                let path = settings::directory()
                    .join(format!("startup-report-{}.json", rust_auto_updator::now()));
                self.export_message = Some(match settings::write_json(&path, &self.inventory) {
                    Ok(()) => Message::formatted(
                        "Saved to {path}",
                        &[("path", path.display().to_string())],
                    ),
                    Err(e) => {
                        Message::formatted("Export failed: {error}", &[("error", e.to_string())])
                    }
                });
            }
        }
        if let Some(text) = &self.export_message {
            ui.label(
                RichText::new(text.render(language))
                    .size(12.)
                    .color(colors.muted),
            );
        }
        ui.add_space(24.);
        ui.label(RichText::new(language.text("Open source · GPLv3 License")).color(colors.muted));
        ui.hyperlink_to(
            language.text("View project on GitHub"),
            "https://github.com/siarheisinelnikau/startup-manager",
        );
        self.message_ui(ui);
    }
}
fn update_text(updates: &Controller, language: Language) -> String {
    if let Some(reason) = updates.disabled_reason() {
        return language.text(reason).into();
    }
    match updates.state() {
        State::Idle => language.text("Ready to check for a newer version.").into(),
        State::Checking => language.text("Checking GitHub releases…").into(),
        State::Current => language.text("You are using the latest version.").into(),
        State::Available(release) => language.format(
            "Version {version} is available.",
            &[("version", release.version.to_string())],
        ),
        State::Downloading { received, total } => language.format(
            "Downloading: {received} / {total} MiB",
            &[
                ("received", format!("{:.1}", *received as f64 / 1048576.)),
                ("total", format!("{:.1}", *total as f64 / 1048576.)),
            ],
        ),
        State::Installing => language.text("Preparing to restart and install…").into(),
        State::Error(error) => language.format(
            "Update check or installation failed: {error}",
            &[("error", error.clone())],
        ),
    }
}

fn format_time(timestamp: u64) -> String {
    let days = (timestamp / 86400) as i64 + 719468;
    let era = days / 146097;
    let day_of_era = days - era * 146097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36524 - day_of_era / 146096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };
    year += i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}  {:02}:{:02} UTC",
        timestamp / 3600 % 24,
        timestamp / 60 % 60
    )
}
fn theme(ctx: &egui::Context, selected: Theme) {
    ctx.set_theme(match selected {
        Theme::Dark => egui::Theme::Dark,
        Theme::Light => egui::Theme::Light,
    });
    ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(match selected {
        Theme::Dark => egui::SystemTheme::Dark,
        Theme::Light => egui::SystemTheme::Light,
    }));
    let colors = selected.colors();
    let mut style = egui::Style::default();
    let mut visuals = match selected {
        Theme::Dark => egui::Visuals::dark(),
        Theme::Light => egui::Visuals::light(),
    };
    visuals.panel_fill = colors.bg;
    visuals.window_fill = colors.panel;
    visuals.extreme_bg_color = colors.bg;
    visuals.faint_bg_color = colors.surface;
    visuals.override_text_color = Some(colors.text);
    visuals.selection.bg_fill = colors.surface;
    visuals.selection.stroke = Stroke::new(1.0_f32, colors.accent);
    visuals.widgets.inactive.bg_fill = colors.surface;
    visuals.widgets.inactive.weak_bg_fill = colors.surface;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, colors.border);
    visuals.widgets.hovered.bg_fill = colors.hovered;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, colors.accent);
    visuals.widgets.active.bg_fill = colors.active;
    style.visuals = visuals;
    style.animation_time = 0.;
    style.spacing.item_spacing = Vec2::new(8., 6.);
    style.spacing.button_padding = Vec2::new(10., 6.);
    style.spacing.interact_size.y = 30.;
    style.spacing.scroll = egui::style::ScrollStyle::solid();
    style
        .text_styles
        .insert(egui::TextStyle::Body, egui::FontId::proportional(14.));
    style
        .text_styles
        .insert(egui::TextStyle::Button, egui::FontId::proportional(13.));
    ctx.set_style(style);
}
/// Keeps the interface on screen under the intro's iris, within `shown`, without letting it
/// take input.
fn quiet(ui: &mut egui::Ui, shown: egui::Rect) {
    let opacity = ui.opacity();
    ui.disable();
    ui.set_opacity(opacity);
    ui.set_clip_rect(ui.clip_rect().intersect(shown));
}
fn load_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    for (name, file) in [
        ("Segoe UI", "segoeui.ttf"),
        ("Segoe UI Semibold", "seguisb.ttf"),
    ] {
        if let Ok(bytes) = std::fs::read(format!("C:\\Windows\\Fonts\\{file}")) {
            fonts
                .font_data
                .insert(name.into(), egui::FontData::from_owned(bytes).into());
        }
    }
    let mut proportional = fonts
        .families
        .remove(&egui::FontFamily::Proportional)
        .unwrap_or_default();
    if fonts.font_data.contains_key("Segoe UI") {
        proportional.insert(0, "Segoe UI".into());
    }
    // The intro's title is set in the semibold face, falling back to the interface font.
    let title = fonts
        .font_data
        .contains_key("Segoe UI Semibold")
        .then(|| "Segoe UI Semibold".to_owned())
        .into_iter()
        .chain(proportional.iter().cloned())
        .collect();
    fonts
        .families
        .insert(egui::FontFamily::Proportional, proportional);
    fonts
        .families
        .insert(egui::FontFamily::Name(launch::TITLE_FONT.into()), title);
    ctx.set_fonts(fonts);
}

fn browse_executable(language: Language) -> Result<Option<PathBuf>> {
    use windows_sys::Win32::UI::{Controls::Dialogs::*, Input::KeyboardAndMouse::GetActiveWindow};
    let mut filename = vec![0u16; 32768];
    let filter: Vec<u16> = format!("{}\0*.exe\0\0", language.text("Applications (*.exe)"))
        .encode_utf16()
        .collect();
    let title: Vec<u16> = format!("{}\0", language.text("Choose a startup application"))
        .encode_utf16()
        .collect();
    let mut dialog: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    dialog.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    dialog.hwndOwner = unsafe { GetActiveWindow() };
    dialog.lpstrFilter = filter.as_ptr();
    dialog.lpstrFile = filename.as_mut_ptr();
    dialog.nMaxFile = filename.len() as u32;
    dialog.lpstrTitle = title.as_ptr();
    dialog.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_DONTADDTORECENT;
    if unsafe { GetOpenFileNameW(&mut dialog) } != 0 {
        let length = filename
            .iter()
            .position(|c| *c == 0)
            .unwrap_or(filename.len());
        return Ok(Some(PathBuf::from(String::from_utf16(
            &filename[..length],
        )?)));
    }
    let error = unsafe { CommDlgExtendedError() };
    anyhow::ensure!(error == 0, "Cannot open the application picker ({error})");
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choosing_each_theme_persists_between_processes() {
        let profile =
            std::env::temp_dir().join(format!("startup-manager-theme-{}", uuid::Uuid::new_v4()));
        for action in ["light", "dark", "verify"] {
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--ignored", "--exact", "ui::tests::theme_restart_probe"])
                .env("LOCALAPPDATA", &profile)
                .env("STARTUP_MANAGER_THEME_TEST", action)
                .status()
                .unwrap();
            assert!(status.success(), "{action} theme probe failed");
        }
        let directory = profile.join("StartupManager");
        std::fs::remove_file(directory.join("settings.json")).unwrap();
        std::fs::remove_dir(directory).unwrap();
        std::fs::remove_dir(profile).unwrap();
    }

    #[test]
    #[ignore = "runs as a child with an isolated settings directory"]
    fn theme_restart_probe() {
        let action = std::env::var("STARTUP_MANAGER_THEME_TEST").unwrap();
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let (worker, _scans) = Worker::pending_scan_fixture();
        let mut desktop = Desktop::construct(&ctx, false, Some(worker), false, settings::load());
        let expected = if action == "dark" {
            Theme::Light
        } else {
            Theme::Dark
        };
        assert_eq!(desktop.appearance(), expected);
        assert_eq!(ctx.style().visuals.dark_mode, expected == Theme::Dark);
        if action == "verify" {
            return;
        }
        desktop.page = Page::Settings;
        let frame = |desktop: &mut Desktop, events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1120., 760.),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| desktop.update(ctx),
            )
        };
        let wanted = if action == "light" { "Light" } else { "Dark" };
        let initial = frame(&mut desktop, vec![]);
        let target = initial
            .platform_output
            .accesskit_update
            .unwrap()
            .nodes
            .into_iter()
            .find_map(|(id, node)| {
                (node.role() == egui::accesskit::Role::Button && node.label() == Some(wanted))
                    .then_some(id)
            })
            .expect("accessible theme button");
        frame(
            &mut desktop,
            vec![egui::Event::AccessKitActionRequest(
                egui::accesskit::ActionRequest {
                    action: egui::accesskit::Action::Click,
                    target,
                    data: None,
                },
            )],
        );
        let selected = if action == "light" {
            Theme::Light
        } else {
            Theme::Dark
        };
        assert_eq!(settings::load().unwrap().theme, selected);
        assert_eq!(ctx.style().visuals.dark_mode, selected == Theme::Dark);
    }

    #[test]
    fn splash_checkbox_persists_both_launch_behaviors() {
        let profile =
            std::env::temp_dir().join(format!("startup-manager-splash-{}", uuid::Uuid::new_v4()));
        let directory = profile.join("StartupManager");
        std::fs::create_dir_all(&directory).unwrap();
        let file = directory.join("settings.json");
        std::fs::write(&file, r#"{"check_on_startup":false,"theme":"light"}"#).unwrap();
        for action in ["disable", "enable", "verify", "reduce"] {
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--ignored", "--exact", "ui::tests::splash_restart_probe"])
                .env("LOCALAPPDATA", &profile)
                .env("STARTUP_MANAGER_SPLASH_TEST", action)
                .status()
                .unwrap();
            assert!(status.success(), "{action} launch probe failed");
        }
        std::fs::remove_file(file).unwrap();
        std::fs::remove_dir(directory).unwrap();
        std::fs::remove_dir(profile).unwrap();
    }

    #[test]
    #[ignore = "runs as a child with an isolated settings directory"]
    fn splash_restart_probe() {
        let action = std::env::var("STARTUP_MANAGER_SPLASH_TEST").unwrap();
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let (worker, scans) = Worker::pending_scan_fixture();
        let motion = action != "reduce";
        let mut desktop = Desktop::construct(&ctx, false, Some(worker), motion, settings::load());
        assert!(matches!(scans.try_recv(), Ok(Command::Scan)));
        assert!(desktop.busy);
        assert!(!desktop.settings.check_on_startup);
        assert_eq!(desktop.settings.theme, Theme::Light);
        let preference = action != "enable";
        assert_eq!(desktop.settings.show_splash_on_launch, preference);

        let mut time = 0.;
        let mut frame = |desktop: &mut Desktop, events| {
            time += 1. / 60.;
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1120., 760.),
                    )),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |ctx| desktop.update(ctx),
            )
        };
        let startup = frame(&mut desktop, vec![]);
        let nodes = startup.platform_output.accesskit_update.unwrap().nodes;
        let list = nodes
            .iter()
            .any(|(_, node)| node.value() == Some("Reading startup locations…"));
        // The intro covers the window, and the list stays hidden until its iris opens.
        assert_eq!(desktop.showing_splash(), preference && motion);
        assert_eq!(list, !(preference && motion));
        if matches!(action.as_str(), "verify" | "reduce") {
            return;
        }

        // The intro's clock starts once Windows presents it; leave it for the settings.
        desktop.splash = None;
        desktop.page = Page::Settings;
        let settings = frame(&mut desktop, vec![]);
        let target = settings
            .platform_output
            .accesskit_update
            .unwrap()
            .nodes
            .into_iter()
            .find_map(|(id, node)| {
                (node.role() == egui::accesskit::Role::CheckBox
                    && node.label() == Some("Show splash screen on launch"))
                .then_some(id)
            })
            .expect("accessible splash checkbox");
        frame(
            &mut desktop,
            vec![egui::Event::AccessKitActionRequest(
                egui::accesskit::ActionRequest {
                    action: egui::accesskit::Action::Click,
                    target,
                    data: None,
                },
            )],
        );
        let persisted = settings::load().unwrap();
        assert_eq!(persisted.show_splash_on_launch, !preference);
        assert!(!persisted.check_on_startup);
        assert_eq!(persisted.theme, Theme::Light);
    }

    #[test]
    fn launch_intro_hides_the_list_until_its_iris_and_ends_on_input() {
        let ctx = egui::Context::default();
        let mut desktop = Desktop::preview(&ctx, "startup").unwrap();
        let run = |desktop: &mut Desktop, time: f64, events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1120., 760.),
                    )),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |ctx| desktop.update(ctx),
            )
        };
        let press = |pos, pressed| {
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ]
        };
        desktop.start_preview_splash();
        let opening = run(&mut desktop, 1., vec![]);
        assert!(desktop.showing_splash() && !desktop.busy);
        // Layout can run before Windows accepts a frame. It must not advance the intro.
        let before_present = run(&mut desktop, 4., vec![]);
        assert_eq!(opening.shapes, before_present.shapes);
        desktop.present_splash(4.);
        let booting = run(&mut desktop, 4.65, vec![]);
        assert!(desktop.showing_splash());
        assert_ne!(opening.shapes, booting.shapes);
        run(&mut desktop, 5.3, vec![]);
        // The list is laid out only once the iris opens onto it.
        assert!(desktop.showing_splash());
        assert_eq!(desktop.capture_metrics()["list"]["total_rows"], 0);
        run(&mut desktop, 5.55, vec![]);
        assert!(desktop.showing_splash());
        let table_during_iris = desktop.capture_metrics()["list"].clone();
        assert_eq!(table_during_iris["total_rows"], 13);
        run(&mut desktop, 5.73, vec![]);
        assert!(!desktop.showing_splash());
        // The iris showed the same table that stays, only clipped to its opening.
        let table = desktop.capture_metrics()["list"].clone();
        for key in ["total_rows", "list_height", "first_name_left"] {
            assert_eq!(table[key], table_during_iris[key], "{key}");
        }
        assert_eq!(table["fully_visible_rows"], 13);

        // Escape runs the ending at once rather than cutting to the list.
        desktop.start_preview_splash();
        run(&mut desktop, 6., vec![]);
        desktop.present_splash(6.);
        run(
            &mut desktop,
            6.1,
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: Some(egui::Key::Escape),
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        assert!(desktop.showing_splash());
        run(&mut desktop, 6.3, vec![]);
        assert!(desktop.showing_splash());
        run(&mut desktop, 6.45, vec![]);
        assert!(!desktop.showing_splash());

        // A click on the scene does the same, and never reaches the controls under it: the
        // toolbar's Add button and the navigation's Settings page.
        for (time, pos) in [(7., egui::pos2(1060., 67.)), (8., egui::pos2(1072., 20.))] {
            desktop.start_preview_splash();
            run(&mut desktop, time, vec![]);
            desktop.present_splash(time);
            run(&mut desktop, time + 0.05, press(pos, true));
            assert!(desktop.showing_splash());
            run(&mut desktop, time + 0.1, press(pos, false));
            assert!(desktop.showing_splash());
            run(&mut desktop, time + 0.4, vec![]);
            assert!(!desktop.showing_splash());
            assert!(!desktop.add_open);
            assert!(desktop.page == Page::Startup);
        }
    }
    #[test]
    fn readable_utc_history_dates() {
        assert_eq!(format_time(0), "1970-01-01  00:00 UTC");
        assert_eq!(format_time(1793491200), "2026-11-01  00:00 UTC");
    }
    fn laid_out(screen: &str, size: egui::Vec2) -> Desktop {
        let ctx = egui::Context::default();
        let mut desktop = Desktop::preview(&ctx, screen).unwrap();
        for frame in 0..4 {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    time: Some(frame as f64 / 60.),
                    ..Default::default()
                },
                |ctx| desktop.update(ctx),
            );
        }
        desktop
    }
    #[test]
    fn thirteen_startup_entries_fit_without_sidebar_or_empty_details_reservation() {
        for size in [egui::vec2(1120., 760.), egui::vec2(900., 620.)] {
            let desktop = laid_out("startup", size);
            let metrics = desktop.capture_metrics();
            assert_eq!(metrics["list"]["total_rows"], 13);
            assert!(
                metrics["list"]["first_name_left"].as_f64().unwrap() <= 64.,
                "Names must remain beside their icons: {metrics}"
            );
            assert_eq!(
                metrics["list"]["fully_visible_rows"], 13,
                "{size:?}: {metrics}"
            );
        }
        let selected = laid_out("selected", egui::vec2(1120., 760.));
        assert_eq!(selected.capture_metrics()["list"]["fully_visible_rows"], 13);
    }
    #[test]
    fn cached_errors_and_export_results_follow_language_changes() {
        let ctx = egui::Context::default();
        let mut desktop = Desktop::preview(&ctx, "startup").unwrap();
        desktop.message = Some((
            true,
            Message::formatted(
                "Operation failed: {error}",
                &[("error", "Access denied: C:\\Apps\\{name}.exe".into())],
            ),
        ));
        desktop.export_message = Some(Message::formatted(
            "Saved to {path}",
            &[("path", "C:\\Русский\\report.json".into())],
        ));
        for (language, error_prefix, saved_prefix) in [
            (Language::Russian, "Ошибка операции:", "Сохранено:"),
            (
                Language::French,
                "Échec de l’opération :",
                "Enregistré dans",
            ),
            (Language::English, "Operation failed:", "Saved to"),
        ] {
            desktop.preview_preferences(&ctx, language, Theme::Light);
            let error = desktop
                .message
                .as_ref()
                .unwrap()
                .1
                .render(desktop.settings.language);
            assert!(error.starts_with(error_prefix), "{error}");
            assert!(error.ends_with("Access denied: C:\\Apps\\{name}.exe"));
            let exported = desktop
                .export_message
                .as_ref()
                .unwrap()
                .render(desktop.settings.language);
            assert!(exported.starts_with(saved_prefix), "{exported}");
            assert!(exported.ends_with("C:\\Русский\\report.json"));
        }
    }
    #[test]
    fn every_language_and_theme_preserves_compact_list_and_settings_layout() {
        for language in Language::ALL {
            for theme in [Theme::Dark, Theme::Light] {
                for screen in ["startup", "settings", "history", "error", "selected"] {
                    let ctx = egui::Context::default();
                    let mut desktop = Desktop::preview(&ctx, screen).unwrap();
                    desktop.preview_preferences(&ctx, language, theme);
                    for frame in 0..4 {
                        let _ = ctx.run(
                            egui::RawInput {
                                screen_rect: Some(egui::Rect::from_min_size(
                                    egui::Pos2::ZERO,
                                    egui::vec2(900., 620.),
                                )),
                                time: Some(frame as f64 / 60.),
                                system_theme: Some(if theme == Theme::Dark {
                                    egui::Theme::Light
                                } else {
                                    egui::Theme::Dark
                                }),
                                ..Default::default()
                            },
                            |ctx| desktop.update(ctx),
                        );
                    }
                    assert_eq!(ctx.style().visuals.dark_mode, theme == Theme::Dark);
                    if screen == "startup" {
                        assert_eq!(
                            desktop.capture_metrics()["list"]["fully_visible_rows"],
                            13,
                            "{} {theme:?}",
                            language.name()
                        );
                    }
                }
            }
        }
    }
    #[test]
    fn large_inventory_only_lays_out_visible_rows() {
        let desktop = laid_out("many", egui::vec2(1120., 760.));
        let metrics = desktop.capture_metrics();
        assert_eq!(metrics["list"]["total_rows"], 500);
        let visible = metrics["list"]["fully_visible_rows"].as_u64().unwrap();
        assert!((13..30).contains(&visible), "{metrics}");
    }
    #[test]
    fn row_selection_and_inline_action_use_the_real_widgets() {
        let ctx = egui::Context::default();
        let mut desktop = Desktop::preview(&ctx, "startup").unwrap();
        let mut frame = 0;
        let mut run = |desktop: &mut Desktop, events: Vec<egui::Event>| {
            frame += 1;
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1120., 760.),
                    )),
                    time: Some(frame as f64 / 60.),
                    events,
                    ..Default::default()
                },
                |ctx| desktop.update(ctx),
            );
        };
        for _ in 0..3 {
            run(&mut desktop, vec![]);
        }
        let point = egui::pos2(80., 142.);
        run(
            &mut desktop,
            vec![
                egui::Event::PointerMoved(point),
                egui::Event::PointerButton {
                    pos: point,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        run(
            &mut desktop,
            vec![egui::Event::PointerButton {
                pos: point,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        assert_eq!(desktop.selected.as_deref(), Some("screen-0"));
        run(&mut desktop, vec![]);
        let point = egui::pos2(1056., 142.);
        run(
            &mut desktop,
            vec![
                egui::Event::PointerMoved(point),
                egui::Event::PointerButton {
                    pos: point,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        run(
            &mut desktop,
            vec![egui::Event::PointerButton {
                pos: point,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        assert!(
            desktop
                .message
                .as_ref()
                .is_some_and(|(_, text)| text.render(Language::English).starts_with("Demo mode:")),
            "The inline action must reach the isolated command dispatcher"
        );
    }
}
