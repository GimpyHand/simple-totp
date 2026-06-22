use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use eframe::egui;

use crate::error::AppResult;
use crate::import::bitwarden;
use crate::paths::AppPaths;
use crate::totp::{self, TotpCode};
use crate::vault::{self, Vault, VaultEntry};

pub struct OtpApp {
    paths: AppPaths,
    screen: Screen,
    password_input: String,
    confirm_password: String,
    master_password: String,
    error: Option<String>,
    status: Option<String>,
    search: String,
    vault: Option<Vault>,
    codes: Vec<(VaultEntry, TotpCode)>,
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
    ImportComplete {
        vault: Vault,
        added: usize,
        skipped: usize,
        total: usize,
    },
    PasswordChanged {
        new_master: String,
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
            master_password: String::new(),
            error: None,
            status: None,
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
            bg_tx: tx,
            bg_rx: rx,
        }
    }

    fn refresh_codes(&mut self) {
        if let Some(vault) = &self.vault {
            self.codes = vault
                .entries
                .iter()
                .filter_map(|entry| {
                    totp::generate_code(entry)
                        .ok()
                        .map(|code| (entry.clone(), code))
                })
                .collect();
            self.last_refresh = Instant::now();
        }
    }

    fn filtered_codes(&self) -> Vec<(VaultEntry, TotpCode)> {
        let q = self.search.to_lowercase();
        self.codes
            .iter()
            .filter(|(entry, _)| {
                q.is_empty()
                    || entry.name.to_lowercase().contains(&q)
                    || entry.issuer.to_lowercase().contains(&q)
            })
            .cloned()
            .collect()
    }

    fn lock(&mut self) {
        self.vault = None;
        self.codes.clear();
        self.password_input.clear();
        self.confirm_password.clear();
        self.master_password.clear();
        self.search.clear();
        self.error = None;
        self.status = None;
        self.screen = Screen::Unlock;
    }

    fn copy_code(&mut self, code: &str) {
        if let Ok(mut clipboard) = arboard::Clipboard::new() {
            if clipboard.set_text(code).is_ok() {
                self.status = Some(format!("Copied {code}"));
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
                BgResult::ImportComplete {
                    vault,
                    added,
                    skipped,
                    total,
                } => {
                    self.show_import_dialog = false;
                    self.import_export_password.clear();
                    self.pending_import_file = None;
                    self.vault = Some(vault);
                    self.screen = Screen::Main;
                    self.refresh_codes();
                    self.status = Some(format!(
                        "Imported {added} entries ({skipped} skipped, {total} total)"
                    ));
                }
                BgResult::PasswordChanged { new_master } => {
                    self.show_change_password_dialog = false;
                    self.change_password_new.clear();
                    self.change_password_confirm.clear();
                    self.master_password = new_master;
                    self.error = None;
                    self.status = Some("Master password changed.".into());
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
}

impl eframe::App for OtpApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_background();
        ctx.request_repaint_after(Duration::from_secs(1));

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("USB OTP");
            ui.add_space(8.0);

            if let Some(err) = &self.error {
                ui.colored_label(egui::Color32::LIGHT_RED, err);
            }
            if let Some(status) = &self.status {
                ui.colored_label(egui::Color32::LIGHT_GREEN, status);
            }

            match self.screen {
                Screen::Setup => self.draw_setup(ui),
                Screen::Unlock => self.draw_unlock(ui),
                Screen::Main => self.draw_main(ui),
            }
        });

        if self.show_import_dialog {
            egui::Window::new("Import Bitwarden Export")
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label("If the export is password-protected, enter the export password:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.import_export_password)
                            .password(true)
                            .desired_width(280.0),
                    );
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
                                    match do_import(&vault_path, &file, export_pw.as_deref(), &master)
                                    {
                                        Ok((vault, added, skipped, total)) => {
                                            BgResult::ImportComplete {
                                                vault,
                                                added,
                                                skipped,
                                                total,
                                            }
                                        }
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
            egui::Window::new("Add OTP Entry")
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label("Name:");
                    ui.text_edit_singleline(&mut self.add_name);
                    ui.label("Issuer (optional):");
                    ui.text_edit_singleline(&mut self.add_issuer);
                    ui.label("Secret (base32 or otpauth:// URI):");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.add_secret)
                            .desired_width(280.0),
                    );
                    ui.horizontal(|ui| {
                        if ui.button("Save").clicked() {
                            let name = self.add_name.clone();
                            let issuer = self.add_issuer.clone();
                            let secret = self.add_secret.clone();
                            let master = self.master_password.clone();
                            let vault_path = self.paths.vault_path.clone();
                            self.spawn(move || match add_entry(
                                &vault_path,
                                &master,
                                &name,
                                &issuer,
                                &secret,
                            ) {
                                Ok((vault, total)) => {
                                    BgResult::ImportComplete {
                                        vault,
                                        added: 1,
                                        skipped: 0,
                                        total,
                                    }
                                }
                                Err(e) => BgResult::Error(e.to_string()),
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
            egui::Window::new("Change Master Password")
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label("Enter a new master password (minimum 8 characters).");
                    ui.label("New password:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.change_password_new)
                            .password(true)
                            .desired_width(280.0),
                    );
                    ui.label("Confirm new password:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.change_password_confirm)
                            .password(true)
                            .desired_width(280.0),
                    );
                    ui.horizontal(|ui| {
                        if ui.button("Change Password").clicked() {
                            let current = self.master_password.clone();
                            let new_password = self.change_password_new.clone();
                            let confirm = self.change_password_confirm.clone();
                            let vault_path = self.paths.vault_path.clone();
                            self.spawn(move || {
                                if let Err(e) =
                                    vault::validate_new_master_password(&new_password, &confirm)
                                {
                                    return BgResult::Error(e.to_string());
                                }
                                match vault::change_master_password(
                                    &vault_path,
                                    &current,
                                    &new_password,
                                ) {
                                    Ok(()) => BgResult::PasswordChanged {
                                        new_master: new_password,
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
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.lock();
    }
}

impl OtpApp {
    fn draw_setup(&mut self, ui: &mut egui::Ui) {
        ui.label("Create a new encrypted vault on this USB drive.");
        ui.add_space(8.0);
        ui.label("Master password:");
        ui.add(
            egui::TextEdit::singleline(&mut self.password_input)
                .password(true)
                .desired_width(280.0),
        );
        ui.label("Confirm password:");
        let response = ui.add(
            egui::TextEdit::singleline(&mut self.confirm_password)
                .password(true)
                .desired_width(280.0),
        );

        let submit = ui.button("Create Vault").clicked()
            || (response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));

        if submit {
            let password = self.password_input.clone();
            let confirm = self.confirm_password.clone();
            let vault_path = self.paths.vault_path.clone();
            self.spawn(move || {
                if password.len() < 8 {
                    return BgResult::Error("password must be at least 8 characters".into());
                }
                if password != confirm {
                    return BgResult::Error("passwords do not match".into());
                }
                if let Err(e) = create_vault(&vault_path, &password) {
                    return BgResult::Error(e.to_string());
                }
                BgResult::SetupComplete
            });
        }
    }

    fn draw_unlock(&mut self, ui: &mut egui::Ui) {
        ui.label("Enter master password to unlock.");
        ui.add_space(8.0);
        let response = ui.add(
            egui::TextEdit::singleline(&mut self.password_input)
                .password(true)
                .desired_width(280.0),
        );

        let unlock = ui.button("Unlock").clicked()
            || (response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));

        if unlock {
            let password = self.password_input.clone();
            self.master_password = password.clone();
            let vault_path = self.paths.vault_path.clone();
            self.spawn(move || match vault::load_vault(&vault_path, &password) {
                Ok(v) => BgResult::Unlocked(v),
                Err(e) => BgResult::Error(e.to_string()),
            });
        }
    }

    fn draw_main(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label("Search:");
            ui.text_edit_singleline(&mut self.search);
            if ui.button("Lock").clicked() {
                self.lock();
            }
            if ui.button("Import Bitwarden").clicked() {
                if let Some(file) = rfd::FileDialog::new()
                    .add_filter("JSON", &["json"])
                    .pick_file()
                {
                    self.pending_import_file = Some(file);
                    self.show_import_dialog = true;
                    self.import_export_password.clear();
                }
            }
            if ui.button("Add Entry").clicked() {
                self.show_add_dialog = true;
                self.add_name.clear();
                self.add_issuer.clear();
                self.add_secret.clear();
            }
            if ui.button("Change Password").clicked() {
                self.show_change_password_dialog = true;
                self.change_password_new.clear();
                self.change_password_confirm.clear();
            }
        });

        ui.add_space(8.0);
        egui::ScrollArea::vertical().show(ui, |ui| {
            let entries = self.filtered_codes();
            if entries.is_empty() {
                ui.label("No matching entries.");
                return;
            }

            for (entry, code) in entries {
                ui.group(|ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.strong(entry.display_name());
                            ui.label(format!(
                                "Code: {}   ({}s remaining)",
                                code.code, code.remaining_seconds
                            ));
                            let progress = code.remaining_seconds as f32 / code.period as f32;
                            ui.add(egui::ProgressBar::new(progress).show_percentage());
                        });
                        if ui.button("Copy").clicked() {
                            self.copy_code(&code.code);
                        }
                    });
                });
                ui.add_space(4.0);
            }
        });
    }
}

fn create_vault(path: &std::path::Path, password: &str) -> AppResult<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let vault = Vault::new();
    vault::create_vault_file(path, password, &vault)
}

fn add_entry(
    vault_path: &std::path::Path,
    master_password: &str,
    name: &str,
    issuer: &str,
    secret: &str,
) -> AppResult<(Vault, usize)> {
    if name.trim().is_empty() || secret.trim().is_empty() {
        return Err(crate::error::AppError::Import(
            "name and secret are required".into(),
        ));
    }

    let entry = if secret.trim().to_lowercase().starts_with("otpauth://") {
        crate::import::bitwarden::parse_totp_for_import(secret.trim(), name)?
    } else {
        VaultEntry::new(name.trim(), issuer.trim(), secret.trim())
    };

    let mut vault = vault::load_vault(vault_path, master_password)?;
    let added = vault.merge_entries(vec![entry]);
    let total = vault.entries.len();
    vault::save_vault(vault_path, master_password, &vault)?;
    Ok((vault, total.max(added)))
}
fn do_import(
    vault_path: &std::path::Path,
    file: &std::path::Path,
    export_password: Option<&str>,
    master_password: &str,
) -> AppResult<(Vault, usize, usize, usize)> {
    let import_result = bitwarden::import_from_file(file, export_password)?;
    let mut vault = vault::load_vault(vault_path, master_password)?;
    let added = vault.merge_entries(import_result.entries);
    let total = vault.entries.len();
    let skipped = import_result.skipped;
    vault::save_vault(vault_path, master_password, &vault)?;
    Ok((vault, added, skipped, total))
}

pub fn run(paths: AppPaths) -> AppResult<()> {
    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([720.0, 520.0])
            .with_min_inner_size([480.0, 360.0]),
        ..Default::default()
    };

    let app = OtpApp::new(paths);
    eframe::run_native(
        "USB OTP",
        native_options,
        Box::new(|_cc| Ok(Box::new(app))),
    )
    .map_err(|e| crate::error::AppError::Crypto(e.to_string()))?;

    Ok(())
}
