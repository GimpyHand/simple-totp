use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, FontFamily, FontId, Frame, Margin, ProgressBar, RichText, Rounding, Sense, Stroke, Vec2};
use zeroize::Zeroizing;

use crate::error::AppResult;
use crate::paths::AppPaths;
use crate::totp::{self, TotpCode};
use crate::vault::{self, Vault, VaultChange, VaultEntry};

const CARD_INNER_MARGIN: f32 = 12.0;
const FORM_MAX_WIDTH: f32 = 380.0;
const CARD_ICON_SIZE: f32 = 26.0;

pub struct OtpApp {
    paths: AppPaths,
    screen: Screen,
    password_input: String,
    confirm_password: String,
    master_password: Zeroizing<String>,
    error: Option<String>,
    status: Option<String>,
    status_clear_at: Option<Instant>,
    search: String,
    vault: Option<Vault>,
    codes: Vec<(VaultEntry, Option<TotpCode>)>,
    last_refresh: Instant,
    clipboard_clear_at: Option<Instant>,
    import_export_password: String,
    show_import_dialog: bool,
    show_add_dialog: bool,
    show_change_password_dialog: bool,
    change_password_new: String,
    change_password_confirm: String,
    add_name: String,
    add_issuer: String,
    add_secret: String,
    pending_import_file: Option<PathBuf>,
    pending_delete_entry: Option<VaultEntry>,
    bg_tx: Sender<BgResult>,
    bg_rx: Receiver<BgResult>,
}

#[derive(PartialEq)]
enum Screen {
    Setup,
    Unlock,
    Main,
}

enum BgResult {
    Unlocked(Vault),
    SetupComplete,
    VaultUpdated {
        change: VaultChange,
    },
    PasswordChanged {
        new_master: Zeroizing<String>,
    },
    Error(String),
}

impl OtpApp {
    pub fn new(paths: AppPaths) -> Self {
        let (tx, rx) = mpsc::channel();
        let vault_exists = paths.vault_path.exists();
        Self {
            paths,
            screen: if vault_exists {
                Screen::Unlock
            } else {
                Screen::Setup
            },
            password_input: String::new(),
            confirm_password: String::new(),
            master_password: Zeroizing::default(),
            error: None,
            status: None,
            status_clear_at: None,
            search: String::new(),
            vault: None,
            codes: Vec::new(),
            last_refresh: Instant::now(),
            clipboard_clear_at: None,
            import_export_password: String::new(),
            show_import_dialog: false,
            show_add_dialog: false,
            show_change_password_dialog: false,
            change_password_new: String::new(),
            change_password_confirm: String::new(),
            add_name: String::new(),
            add_issuer: String::new(),
            add_secret: String::new(),
            pending_import_file: None,
            pending_delete_entry: None,
            bg_tx: tx,
            bg_rx: rx,
        }
    }

    fn refresh_codes(&mut self) {
        if let Some(vault) = &self.vault {
            self.codes = vault
                .entries
                .iter()
                .map(|entry| {
                    let code = totp::generate_code(entry).ok();
                    (entry.clone(), code)
                })
                .collect();
            self.last_refresh = Instant::now();
        }
    }

    fn filtered_codes(&self) -> Vec<(VaultEntry, Option<TotpCode>)> {
        let q = self.search.to_lowercase();
        self.codes
            .iter()
            .filter(|(entry, _)| {
                q.is_empty()
                    || entry.name.to_lowercase().contains(&q)
                    || entry.issuer.to_lowercase().contains(&q)
                    || entry.primary_label().to_lowercase().contains(&q)
            })
            .cloned()
            .collect()
    }

    fn lock(&mut self) {
        self.vault = None;
        self.codes.clear();
        self.password_input.clear();
        self.confirm_password.clear();
        self.master_password = Zeroizing::default();
        self.search.clear();
        self.error = None;
        self.status = None;
        self.status_clear_at = None;
        self.screen = Screen::Unlock;
    }

    fn set_transient_status(&mut self, message: impl Into<String>) {
        self.status = Some(message.into());
        self.status_clear_at = Some(Instant::now() + Duration::from_secs(5));
    }

    fn copy_code(&mut self, code: &str) {
        if let Ok(mut clipboard) = arboard::Clipboard::new() {
            if clipboard.set_text(code).is_ok() {
                self.set_transient_status(format!("Copied {code}"));
                self.clipboard_clear_at = Some(Instant::now() + Duration::from_secs(30));
            }
        }
    }

    fn poll_background(&mut self) {
        while let Ok(result) = self.bg_rx.try_recv() {
            match result {
                BgResult::Unlocked(vault) => {
                    self.vault = Some(vault);
                    self.password_input.clear();
                    self.error = None;
                    self.status = None;
                    self.status_clear_at = None;
                    self.screen = Screen::Main;
                    self.refresh_codes();
                }
                BgResult::SetupComplete => {
                    self.password_input.clear();
                    self.confirm_password.clear();
                    self.error = None;
                    self.status = Some("Vault created. Unlock to continue.".into());
                    self.screen = Screen::Unlock;
                }
                BgResult::VaultUpdated { change } => {
                    self.show_import_dialog = false;
                    self.show_add_dialog = false;
                    self.import_export_password.clear();
                    self.pending_import_file = None;
                    self.pending_delete_entry = None;
                    self.vault = Some(change.vault);
                    self.screen = Screen::Main;
                    self.refresh_codes();
                    let msg = if change.removed == 1 {
                        "Entry removed.".to_string()
                    } else if change.added == 1 && change.skipped == 0 {
                        "Entry added.".to_string()
                    } else {
                        format!(
                            "Imported {} entries ({} skipped, {} total)",
                            change.added, change.skipped, change.total
                        )
                    };
                    self.set_transient_status(msg);
                }
                BgResult::PasswordChanged { new_master } => {
                    self.show_change_password_dialog = false;
                    self.change_password_new.clear();
                    self.change_password_confirm.clear();
                    self.master_password = new_master;
                    self.error = None;
                    self.set_transient_status("Master password changed.");
                }
                BgResult::Error(msg) => {
                    self.error = Some(msg);
                }
            }
        }

        if self.screen == Screen::Main && self.last_refresh.elapsed() >= Duration::from_secs(1) {
            self.refresh_codes();
        }

        if let Some(clear_at) = self.clipboard_clear_at {
            if Instant::now() >= clear_at {
                if let Ok(mut clipboard) = arboard::Clipboard::new() {
                    let _ = clipboard.set_text("");
                }
                self.clipboard_clear_at = None;
            }
        }

        if let Some(clear_at) = self.status_clear_at {
            if Instant::now() >= clear_at {
                self.status = None;
                self.status_clear_at = None;
            }
        }
    }

    fn spawn<F>(&self, f: F)
    where
        F: FnOnce() -> BgResult + Send + 'static,
    {
        let tx = self.bg_tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(f());
        });
    }

    fn draw_messages(&self, ui: &mut egui::Ui) {
        if let Some(err) = &self.error {
            Frame::none()
                .fill(Color32::from_rgb(80, 28, 28))
                .rounding(Rounding::same(6.0))
                .inner_margin(Margin::symmetric(10.0, 6.0))
                .show(ui, |ui| {
                    ui.label(RichText::new(err).color(Color32::from_rgb(255, 180, 180)));
                });
            ui.add_space(6.0);
        }
        if let Some(status) = &self.status {
            Frame::none()
                .fill(Color32::from_rgb(24, 56, 36))
                .rounding(Rounding::same(6.0))
                .inner_margin(Margin::symmetric(10.0, 6.0))
                .show(ui, |ui| {
                    ui.label(RichText::new(status).color(Color32::from_rgb(160, 230, 180)));
                });
            ui.add_space(6.0);
        }
    }
}

impl eframe::App for OtpApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_background();
        ctx.request_repaint_after(Duration::from_secs(1));

        match self.screen {
            Screen::Main => {
                egui::TopBottomPanel::top("toolbar")
                    .resizable(false)
                    .show_separator_line(true)
                    .show(ctx, |ui| {
                        ui.add_space(4.0);
                        ui.heading("USB OTP");
                        self.draw_messages(ui);
                        self.draw_toolbar(ui);
                        ui.add_space(4.0);
                    });

                egui::CentralPanel::default().show(ctx, |ui| {
                    self.draw_entry_list(ui);
                });
            }
            Screen::Setup | Screen::Unlock => {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.add_space(24.0);
                        ui.set_max_width(FORM_MAX_WIDTH);
                        ui.heading("USB OTP");
                        ui.add_space(12.0);
                        self.draw_messages(ui);
                        match self.screen {
                            Screen::Setup => self.draw_setup(ui),
                            Screen::Unlock => self.draw_unlock(ui),
                            Screen::Main => {}
                        }
                    });
                });
            }
        }

        self.draw_dialogs(ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.lock();
    }
}

impl OtpApp {
    fn draw_toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label("Search");
            let search_width = (ui.available_width() - 140.0).max(160.0);
            ui.add(
                egui::TextEdit::singleline(&mut self.search)
                    .hint_text("site or account…")
                    .desired_width(search_width),
            );

            if ui.button("Lock").clicked() {
                self.lock();
            }

            ui.menu_button("Menu ▾", |ui| {
                if ui.button("Import Bitwarden…").clicked() {
                    ui.close_menu();
                    if let Some(file) = rfd::FileDialog::new()
                        .add_filter("JSON", &["json"])
                        .pick_file()
                    {
                        self.pending_import_file = Some(file);
                        self.show_import_dialog = true;
                        self.import_export_password.clear();
                    }
                }
                if ui.button("Add entry…").clicked() {
                    ui.close_menu();
                    self.show_add_dialog = true;
                    self.add_name.clear();
                    self.add_issuer.clear();
                    self.add_secret.clear();
                }
                if ui.button("Change password…").clicked() {
                    ui.close_menu();
                    self.show_change_password_dialog = true;
                    self.change_password_new.clear();
                    self.change_password_confirm.clear();
                }
            });
        });

        if let Some(vault) = &self.vault {
            ui.label(
                RichText::new(format!("{} accounts", vault.entries.len()))
                    .weak()
                    .size(12.0),
            );
        }
    }

    fn draw_entry_list(&mut self, ui: &mut egui::Ui) {
        let entries = self.filtered_codes();
        if entries.is_empty() {
            ui.vertical_centered(|ui| {
                ui.add_space(32.0);
                ui.label(RichText::new("No matching entries.").weak());
            });
            return;
        }

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width(ui.max_rect().width());
                ui.spacing_mut().item_spacing.y = 8.0;

                for (entry, code) in entries {
                    match draw_entry_card(ui, &entry, code.as_ref()) {
                        CardAction::Copy => {
                            if let Some(code) = &code {
                                self.copy_code(&code.code);
                            }
                        }
                        CardAction::Delete => {
                            self.pending_delete_entry = Some(entry);
                        }
                        CardAction::None => {}
                    }
                }
            });
    }

    fn draw_setup(&mut self, ui: &mut egui::Ui) {
        ui.label("Create a new encrypted vault on this USB drive.");
        ui.add_space(12.0);
        ui.label("Master password");
        let response = ui.add(
            egui::TextEdit::singleline(&mut self.password_input)
                .password(true)
                .desired_width(f32::INFINITY),
        );
        ui.add_space(8.0);
        ui.label("Confirm password");
        ui.add(
            egui::TextEdit::singleline(&mut self.confirm_password)
                .password(true)
                .desired_width(f32::INFINITY),
        );
        ui.add_space(12.0);

        let submit = ui.button("Create vault").clicked()
            || (response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));

        if submit {
            let password = self.password_input.clone();
            let confirm = self.confirm_password.clone();
            let vault_path = self.paths.vault_path.clone();
            self.spawn(move || match vault::init_vault(&vault_path, &password, &confirm) {
                Ok(()) => BgResult::SetupComplete,
                Err(e) => BgResult::Error(e.to_string()),
            });
        }
    }

    fn draw_unlock(&mut self, ui: &mut egui::Ui) {
        ui.label("Enter your master password to unlock.");
        ui.add_space(12.0);
        let response = ui.add(
            egui::TextEdit::singleline(&mut self.password_input)
                .password(true)
                .desired_width(f32::INFINITY),
        );
        ui.add_space(12.0);

        let unlock = ui.button("Unlock").clicked()
            || (response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));

        if unlock {
            let password = self.password_input.clone();
            self.master_password = Zeroizing::new(password.clone());
            let vault_path = self.paths.vault_path.clone();
            self.spawn(move || match vault::load_vault(&vault_path, &password) {
                Ok(v) => BgResult::Unlocked(v),
                Err(e) => BgResult::Error(e.to_string()),
            });
        }
    }

    fn draw_dialogs(&mut self, ctx: &egui::Context) {
        if self.show_import_dialog {
            egui::Window::new("Import Bitwarden export")
                .collapsible(false)
                .resizable(false)
                .default_width(360.0)
                .show(ctx, |ui| {
                    ui.label("If the export is password-protected, enter the export password.");
                    ui.add_space(6.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.import_export_password)
                            .password(true)
                            .desired_width(f32::INFINITY),
                    );
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Import").clicked() {
                            if let Some(file) = self.pending_import_file.clone() {
                                let export_pw = if self.import_export_password.is_empty() {
                                    None
                                } else {
                                    Some(self.import_export_password.clone())
                                };
                                let master = self.master_password.clone();
                                let vault_path = self.paths.vault_path.clone();
                                self.spawn(move || {
                                    match vault::import_bitwarden(
                                        &vault_path,
                                        &file,
                                        export_pw.as_deref(),
                                        &master,
                                    ) {
                                        Ok(change) => BgResult::VaultUpdated { change },
                                        Err(e) => BgResult::Error(e.to_string()),
                                    }
                                });
                            }
                        }
                        if ui.button("Cancel").clicked() {
                            self.show_import_dialog = false;
                            self.pending_import_file = None;
                        }
                    });
                });
        }

        if self.show_add_dialog {
            egui::Window::new("Add OTP entry")
                .collapsible(false)
                .resizable(false)
                .default_width(360.0)
                .show(ctx, |ui| {
                    ui.label("Name");
                    ui.text_edit_singleline(&mut self.add_name);
                    ui.label("Issuer (optional)");
                    ui.text_edit_singleline(&mut self.add_issuer);
                    ui.label("Secret (base32 or otpauth:// URI)");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.add_secret)
                            .desired_width(f32::INFINITY),
                    );
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Save").clicked() {
                            let name = self.add_name.clone();
                            let issuer = self.add_issuer.clone();
                            let secret = self.add_secret.clone();
                            let master = self.master_password.clone();
                            let vault_path = self.paths.vault_path.clone();
                            self.spawn(move || {
                                match vault::add_entry(&vault_path, &master, &name, &issuer, &secret)
                                {
                                    Ok(change) => BgResult::VaultUpdated { change },
                                    Err(e) => BgResult::Error(e.to_string()),
                                }
                            });
                            self.show_add_dialog = false;
                        }
                        if ui.button("Cancel").clicked() {
                            self.show_add_dialog = false;
                        }
                    });
                });
        }

        if self.show_change_password_dialog {
            egui::Window::new("Change master password")
                .collapsible(false)
                .resizable(false)
                .default_width(360.0)
                .show(ctx, |ui| {
                    ui.label("Minimum 8 characters.");
                    ui.label("New password");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.change_password_new)
                            .password(true)
                            .desired_width(f32::INFINITY),
                    );
                    ui.label("Confirm new password");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.change_password_confirm)
                            .password(true)
                            .desired_width(f32::INFINITY),
                    );
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Change password").clicked() {
                            let current = self.master_password.clone();
                            let new_password = self.change_password_new.clone();
                            let confirm = self.change_password_confirm.clone();
                            let vault_path = self.paths.vault_path.clone();
                            self.spawn(move || {
                                match vault::change_master_password_confirmed(
                                    &vault_path,
                                    &current,
                                    &new_password,
                                    &confirm,
                                ) {
                                    Ok(()) => BgResult::PasswordChanged {
                                        new_master: Zeroizing::new(new_password),
                                    },
                                    Err(e) => BgResult::Error(e.to_string()),
                                }
                            });
                        }
                        if ui.button("Cancel").clicked() {
                            self.show_change_password_dialog = false;
                            self.change_password_new.clear();
                            self.change_password_confirm.clear();
                        }
                    });
                });
        }

        if let Some(entry) = self.pending_delete_entry.clone() {
            let label = entry.primary_label();
            let mut open = true;
            egui::Window::new("Remove entry")
                .collapsible(false)
                .resizable(false)
                .default_width(360.0)
                .open(&mut open)
                .show(ctx, |ui| {
                    ui.label(format!("Remove \"{label}\"? This cannot be undone."));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Remove").clicked() {
                            let id = entry.id;
                            let master = self.master_password.clone();
                            let vault_path = self.paths.vault_path.clone();
                            self.spawn(move || {
                                match vault::remove_entry_by_id(&vault_path, &master, id) {
                                    Ok(change) => BgResult::VaultUpdated { change },
                                    Err(e) => BgResult::Error(e.to_string()),
                                }
                            });
                            self.pending_delete_entry = None;
                        }
                        if ui.button("Cancel").clicked() {
                            self.pending_delete_entry = None;
                        }
                    });
                });
            if !open {
                self.pending_delete_entry = None;
            }
        }
    }
}

enum CardAction {
    None,
    Copy,
    Delete,
}

fn draw_entry_card(ui: &mut egui::Ui, entry: &VaultEntry, code: Option<&TotpCode>) -> CardAction {
    let mut action = CardAction::None;
    Frame::group(ui.style())
        .rounding(Rounding::same(8.0))
        .inner_margin(Margin::same(CARD_INNER_MARGIN))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());

            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_max_width(ui.available_width() * 0.55);
                    ui.label(
                        RichText::new(entry.primary_label())
                            .strong()
                            .size(16.0),
                    );
                    if let Some(account) = entry.secondary_label() {
                        ui.label(RichText::new(account).weak().size(12.0));
                    }
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icon_button_trash(ui).clicked() {
                        action = CardAction::Delete;
                    }
                    if let Some(code) = code {
                        if icon_button_copy(ui).clicked() {
                            action = CardAction::Copy;
                        }
                        ui.label(
                            RichText::new(&code.code)
                                .font(FontId::new(28.0, FontFamily::Monospace))
                                .strong(),
                        );
                    } else {
                        ui.label(RichText::new("Invalid secret").color(Color32::from_rgb(255, 140, 140)));
                    }
                });
            });

            if let Some(code) = code {
                ui.add_space(6.0);

                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("{}s", code.remaining_seconds))
                            .weak()
                            .size(11.0),
                    );
                    let bar_width = ui.available_width();
                    let progress = code.remaining_seconds as f32 / code.period as f32;
                    ui.add(ProgressBar::new(progress).desired_width(bar_width));
                });
            }
        });
    action
}

fn icon_button(ui: &mut egui::Ui, hover_label: &str, draw: impl FnOnce(&egui::Painter, egui::Rect, Color32)) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(CARD_ICON_SIZE), Sense::click());

    if ui.is_rect_visible(rect) {
        let visuals = ui.style().interact(&response);
        if response.hovered() || response.has_focus() {
            ui.painter().rect_filled(rect, 4.0, visuals.weak_bg_fill);
        }
        draw(ui.painter(), rect, visuals.fg_stroke.color);
    }

    response.on_hover_text(hover_label)
}

fn icon_button_copy(ui: &mut egui::Ui) -> egui::Response {
    icon_button(ui, "Copy", |painter, rect, color| {
        let stroke = Stroke::new(1.5, color);
        let pad = 5.0;
        let w = rect.width() - pad * 2.0 - 3.0;
        let h = rect.height() - pad * 2.0 - 3.0;
        let back = egui::Rect::from_min_size(
            rect.min + Vec2::new(pad + 3.0, pad),
            Vec2::new(w, h),
        );
        let front = egui::Rect::from_min_size(
            rect.min + Vec2::new(pad, pad + 3.0),
            Vec2::new(w, h),
        );
        painter.rect_stroke(back, 2.0, stroke);
        painter.rect_stroke(front, 2.0, stroke);
    })
}

fn icon_button_trash(ui: &mut egui::Ui) -> egui::Response {
    icon_button(ui, "Remove", |painter, rect, _color| {
        let stroke = Stroke::new(1.5, Color32::from_rgb(255, 140, 140));
        let cx = rect.center().x;
        let top = rect.min.y + 5.0;
        let body_top = top + 5.0;
        let body_bottom = rect.max.y - 5.0;
        let body_left = rect.min.x + 7.0;
        let body_right = rect.max.x - 7.0;

        painter.line_segment(
            [egui::pos2(body_left, top + 2.0), egui::pos2(body_right, top + 2.0)],
            stroke,
        );
        painter.line_segment(
            [egui::pos2(cx - 3.0, top), egui::pos2(cx + 3.0, top)],
            stroke,
        );
        painter.line_segment(
            [egui::pos2(body_left, body_top), egui::pos2(body_left + 2.0, body_bottom)],
            stroke,
        );
        painter.line_segment(
            [egui::pos2(body_right, body_top), egui::pos2(body_right - 2.0, body_bottom)],
            stroke,
        );
        painter.line_segment(
            [egui::pos2(body_left + 2.0, body_bottom), egui::pos2(body_right - 2.0, body_bottom)],
            stroke,
        );
        painter.line_segment(
            [egui::pos2(body_left, body_top), egui::pos2(body_right, body_top)],
            stroke,
        );
        let mid = (body_left + body_right) * 0.5;
        for offset in [-3.0_f32, 0.0, 3.0] {
            painter.line_segment(
                [
                    egui::pos2(mid + offset, body_top + 3.0),
                    egui::pos2(mid + offset, body_bottom - 2.0),
                ],
                Stroke::new(1.0, stroke.color),
            );
        }
    })
}

fn apply_theme(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    style.spacing.window_margin = Margin::same(12.0);
    style.visuals.window_rounding = Rounding::same(8.0);
    style.visuals.widgets.inactive.rounding = Rounding::same(6.0);
    style.visuals.widgets.active.rounding = Rounding::same(6.0);
    style.visuals.widgets.hovered.rounding = Rounding::same(6.0);
    ctx.set_style(style);
}

pub fn run(paths: AppPaths) -> AppResult<()> {
    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([420.0, 640.0])
            .with_min_inner_size([360.0, 400.0]),
        ..Default::default()
    };

    let app = OtpApp::new(paths);
    eframe::run_native(
        "USB OTP",
        native_options,
        Box::new(|cc| {
            apply_theme(&cc.egui_ctx);
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| crate::error::AppError::Gui(e.to_string()))?;

    Ok(())
}
