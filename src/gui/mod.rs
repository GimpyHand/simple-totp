use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, FontFamily, FontId, Frame, Margin, ProgressBar, RichText, Rounding, Vec2};
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::error::AppResult;
use crate::paths::AppPaths;
use crate::totp::{self, TotpCode};
use crate::vault::{
    self, CardEntry, CardInput, IdentityEntry, IdentityInput, LoginEntry, LoginInput,
    SecureNoteEntry, SecureNoteInput, Vault, VaultChange, VaultEntry,
};

const CARD_INNER_MARGIN: f32 = 12.0;
const FORM_MAX_WIDTH: f32 = 380.0;
const CARD_ICON_GAP: f32 = 12.0;
const CARD_ICON_SIZE: f32 = 20.0;

// Lucide icons (ISC) — Brain default set per wiki/tools/lucide-icons.md
const LUCIDE_EYE: egui::ImageSource<'static> =
    egui::include_image!("../../packaging/icons/lucide/eye.png");
const LUCIDE_EYE_OFF: egui::ImageSource<'static> =
    egui::include_image!("../../packaging/icons/lucide/eye-off.png");
const LUCIDE_USER: egui::ImageSource<'static> =
    egui::include_image!("../../packaging/icons/lucide/user.png");
const LUCIDE_KEY: egui::ImageSource<'static> =
    egui::include_image!("../../packaging/icons/lucide/key-round.png");
const LUCIDE_PENCIL: egui::ImageSource<'static> =
    egui::include_image!("../../packaging/icons/lucide/pencil.png");
const LUCIDE_TRASH: egui::ImageSource<'static> =
    egui::include_image!("../../packaging/icons/lucide/trash-2.png");
const LUCIDE_COPY: egui::ImageSource<'static> =
    egui::include_image!("../../packaging/icons/lucide/copy.png");
const TRASH_TINT: Color32 = Color32::from_rgb(255, 140, 140);

pub struct OtpApp {
    paths: AppPaths,
    screen: Screen,
    main_tab: MainTab,
    password_input: String,
    confirm_password: String,
    master_password: Zeroizing<String>,
    error: Option<String>,
    status: Option<String>,
    status_clear_at: Option<Instant>,
    search: String,
    vault: Option<Vault>,
    codes: Vec<(VaultEntry, Option<TotpCode>)>,
    login_codes: Vec<(LoginEntry, Option<TotpCode>)>,
    revealed_passwords: HashSet<Uuid>,
    last_refresh: Instant,
    clipboard_clear_at: Option<Instant>,
    import_export_password: String,
    show_import_dialog: bool,
    show_entry_form: bool,
    show_login_form: bool,
    show_note_form: bool,
    show_card_form: bool,
    show_identity_form: bool,
    show_change_password_dialog: bool,
    editing_entry_id: Option<Uuid>,
    editing_login_id: Option<Uuid>,
    editing_note_id: Option<Uuid>,
    editing_card_id: Option<Uuid>,
    editing_identity_id: Option<Uuid>,
    change_password_new: String,
    change_password_confirm: String,
    add_name: String,
    add_issuer: String,
    add_secret: String,
    add_login_name: String,
    add_login_username: String,
    add_login_password: String,
    add_login_url: String,
    add_login_notes: String,
    add_login_totp: String,
    add_note_name: String,
    add_note_body: String,
    add_card_name: String,
    add_card_notes: String,
    add_card_cardholder: String,
    add_card_brand: String,
    add_card_number: String,
    add_card_exp_month: String,
    add_card_exp_year: String,
    add_card_code: String,
    add_identity_name: String,
    add_identity_notes: String,
    add_identity_title: String,
    add_identity_first_name: String,
    add_identity_middle_name: String,
    add_identity_last_name: String,
    add_identity_address1: String,
    add_identity_address2: String,
    add_identity_address3: String,
    add_identity_city: String,
    add_identity_state: String,
    add_identity_postal_code: String,
    add_identity_country: String,
    add_identity_company: String,
    add_identity_email: String,
    add_identity_phone: String,
    add_identity_ssn: String,
    add_identity_username: String,
    add_identity_passport: String,
    add_identity_license: String,
    pending_import_file: Option<PathBuf>,
    pending_delete_entry: Option<VaultEntry>,
    pending_delete_login: Option<LoginEntry>,
    pending_delete_note: Option<SecureNoteEntry>,
    pending_delete_card: Option<CardEntry>,
    pending_delete_identity: Option<IdentityEntry>,
    bg_tx: Sender<BgResult>,
    bg_rx: Receiver<BgResult>,
}

#[derive(PartialEq)]
enum Screen {
    Setup,
    Unlock,
    Main,
}

#[derive(PartialEq)]
enum MainTab {
    Passwords,
    Authenticator,
}

enum BgResult {
    Unlocked(Vault),
    SetupComplete,
    VaultUpdated { change: VaultChange },
    PasswordChanged { new_master: Zeroizing<String> },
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
            main_tab: MainTab::Passwords,
            password_input: String::new(),
            confirm_password: String::new(),
            master_password: Zeroizing::default(),
            error: None,
            status: None,
            status_clear_at: None,
            search: String::new(),
            vault: None,
            codes: Vec::new(),
            login_codes: Vec::new(),
            revealed_passwords: HashSet::new(),
            last_refresh: Instant::now(),
            clipboard_clear_at: None,
            import_export_password: String::new(),
            show_import_dialog: false,
            show_entry_form: false,
            show_login_form: false,
            show_note_form: false,
            show_card_form: false,
            show_identity_form: false,
            show_change_password_dialog: false,
            editing_entry_id: None,
            editing_login_id: None,
            editing_note_id: None,
            editing_card_id: None,
            editing_identity_id: None,
            change_password_new: String::new(),
            change_password_confirm: String::new(),
            add_name: String::new(),
            add_issuer: String::new(),
            add_secret: String::new(),
            add_login_name: String::new(),
            add_login_username: String::new(),
            add_login_password: String::new(),
            add_login_url: String::new(),
            add_login_notes: String::new(),
            add_login_totp: String::new(),
            add_note_name: String::new(),
            add_note_body: String::new(),
            add_card_name: String::new(),
            add_card_notes: String::new(),
            add_card_cardholder: String::new(),
            add_card_brand: String::new(),
            add_card_number: String::new(),
            add_card_exp_month: String::new(),
            add_card_exp_year: String::new(),
            add_card_code: String::new(),
            add_identity_name: String::new(),
            add_identity_notes: String::new(),
            add_identity_title: String::new(),
            add_identity_first_name: String::new(),
            add_identity_middle_name: String::new(),
            add_identity_last_name: String::new(),
            add_identity_address1: String::new(),
            add_identity_address2: String::new(),
            add_identity_address3: String::new(),
            add_identity_city: String::new(),
            add_identity_state: String::new(),
            add_identity_postal_code: String::new(),
            add_identity_country: String::new(),
            add_identity_company: String::new(),
            add_identity_email: String::new(),
            add_identity_phone: String::new(),
            add_identity_ssn: String::new(),
            add_identity_username: String::new(),
            add_identity_passport: String::new(),
            add_identity_license: String::new(),
            pending_import_file: None,
            pending_delete_entry: None,
            pending_delete_login: None,
            pending_delete_note: None,
            pending_delete_card: None,
            pending_delete_identity: None,
            bg_tx: tx,
            bg_rx: rx,
        }
    }

    fn refresh_codes(&mut self) {
        if let Some(vault) = &self.vault {
            self.codes = vault
                .totp_entries()
                .map(|entry| {
                    let code = totp::generate_code(entry).ok();
                    (entry.clone(), code)
                })
                .collect();
            self.login_codes = vault
                .logins()
                .map(|login| {
                    let code = login
                        .totp
                        .as_ref()
                        .and_then(|fields| totp::generate_code_from_totp_fields(fields).ok());
                    (login.clone(), code)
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

    fn filtered_logins(&self) -> Vec<(LoginEntry, Option<TotpCode>)> {
        let q = self.search.to_lowercase();
        self.login_codes
            .iter()
            .filter(|(login, _)| {
                q.is_empty()
                    || login.name.to_lowercase().contains(&q)
                    || login.username.to_lowercase().contains(&q)
                    || login.url.to_lowercase().contains(&q)
                    || login.notes.to_lowercase().contains(&q)
            })
            .cloned()
            .collect()
    }

    fn filtered_secure_notes(&self) -> Vec<SecureNoteEntry> {
        let q = self.search.to_lowercase();
        self.vault
            .as_ref()
            .map(|vault| {
                vault
                    .secure_notes()
                    .filter(|note| {
                        q.is_empty()
                            || note.name.to_lowercase().contains(&q)
                            || note.notes.to_lowercase().contains(&q)
                    })
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    fn filtered_cards(&self) -> Vec<CardEntry> {
        let q = self.search.to_lowercase();
        self.vault
            .as_ref()
            .map(|vault| {
                vault
                    .cards()
                    .filter(|card| {
                        q.is_empty()
                            || card.name.to_lowercase().contains(&q)
                            || card.brand.to_lowercase().contains(&q)
                            || card.cardholder_name.to_lowercase().contains(&q)
                            || card.number.to_lowercase().contains(&q)
                            || card.notes.to_lowercase().contains(&q)
                    })
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    fn filtered_identities(&self) -> Vec<IdentityEntry> {
        let q = self.search.to_lowercase();
        self.vault
            .as_ref()
            .map(|vault| {
                vault
                    .identities()
                    .filter(|identity| {
                        q.is_empty()
                            || identity.name.to_lowercase().contains(&q)
                            || identity.full_name().to_lowercase().contains(&q)
                            || identity.email.to_lowercase().contains(&q)
                            || identity.phone.to_lowercase().contains(&q)
                            || identity.username.to_lowercase().contains(&q)
                            || identity.company.to_lowercase().contains(&q)
                            || identity.notes.to_lowercase().contains(&q)
                    })
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    fn filtered_password_rows(&self) -> Vec<PasswordRow> {
        let mut rows = Vec::new();
        for (login, code) in self.filtered_logins() {
            rows.push(PasswordRow::Login { login, code });
        }
        for note in self.filtered_secure_notes() {
            rows.push(PasswordRow::SecureNote(note));
        }
        for card in self.filtered_cards() {
            rows.push(PasswordRow::Card(card));
        }
        for identity in self.filtered_identities() {
            rows.push(PasswordRow::Identity(identity));
        }
        rows.sort_by(|a, b| a.sort_key().cmp(&b.sort_key()));
        rows
    }

    fn open_add_login_form(&mut self) {
        self.editing_login_id = None;
        self.add_login_name.clear();
        self.add_login_username.clear();
        self.add_login_password.clear();
        self.add_login_url.clear();
        self.add_login_notes.clear();
        self.add_login_totp.clear();
        self.show_login_form = true;
    }

    fn open_edit_login_form(&mut self, login: &LoginEntry) {
        self.editing_login_id = Some(login.id);
        self.add_login_name = login.name.clone();
        self.add_login_username = login.username.clone();
        self.add_login_password = login.password.clone();
        self.add_login_url = login.url.clone();
        self.add_login_notes = login.notes.clone();
        self.add_login_totp = login
            .totp
            .as_ref()
            .map(|t| t.secret.clone())
            .unwrap_or_default();
        self.show_login_form = true;
    }

    fn open_add_note_form(&mut self) {
        self.editing_note_id = None;
        self.add_note_name.clear();
        self.add_note_body.clear();
        self.show_note_form = true;
    }

    fn open_edit_note_form(&mut self, note: &SecureNoteEntry) {
        self.editing_note_id = Some(note.id);
        self.add_note_name = note.name.clone();
        self.add_note_body = note.notes.clone();
        self.show_note_form = true;
    }

    fn open_add_card_form(&mut self) {
        self.editing_card_id = None;
        self.add_card_name.clear();
        self.add_card_notes.clear();
        self.add_card_cardholder.clear();
        self.add_card_brand.clear();
        self.add_card_number.clear();
        self.add_card_exp_month.clear();
        self.add_card_exp_year.clear();
        self.add_card_code.clear();
        self.show_card_form = true;
    }

    fn open_edit_card_form(&mut self, card: &CardEntry) {
        self.editing_card_id = Some(card.id);
        self.add_card_name = card.name.clone();
        self.add_card_notes = card.notes.clone();
        self.add_card_cardholder = card.cardholder_name.clone();
        self.add_card_brand = card.brand.clone();
        self.add_card_number = card.number.clone();
        self.add_card_exp_month = card.exp_month.clone();
        self.add_card_exp_year = card.exp_year.clone();
        self.add_card_code = card.code.clone();
        self.show_card_form = true;
    }

    fn open_add_identity_form(&mut self) {
        self.editing_identity_id = None;
        self.add_identity_name.clear();
        self.add_identity_notes.clear();
        self.add_identity_title.clear();
        self.add_identity_first_name.clear();
        self.add_identity_middle_name.clear();
        self.add_identity_last_name.clear();
        self.add_identity_address1.clear();
        self.add_identity_address2.clear();
        self.add_identity_address3.clear();
        self.add_identity_city.clear();
        self.add_identity_state.clear();
        self.add_identity_postal_code.clear();
        self.add_identity_country.clear();
        self.add_identity_company.clear();
        self.add_identity_email.clear();
        self.add_identity_phone.clear();
        self.add_identity_ssn.clear();
        self.add_identity_username.clear();
        self.add_identity_passport.clear();
        self.add_identity_license.clear();
        self.show_identity_form = true;
    }

    fn open_edit_identity_form(&mut self, identity: &IdentityEntry) {
        self.editing_identity_id = Some(identity.id);
        self.add_identity_name = identity.name.clone();
        self.add_identity_notes = identity.notes.clone();
        self.add_identity_title = identity.title.clone();
        self.add_identity_first_name = identity.first_name.clone();
        self.add_identity_middle_name = identity.middle_name.clone();
        self.add_identity_last_name = identity.last_name.clone();
        self.add_identity_address1 = identity.address1.clone();
        self.add_identity_address2 = identity.address2.clone();
        self.add_identity_address3 = identity.address3.clone();
        self.add_identity_city = identity.city.clone();
        self.add_identity_state = identity.state.clone();
        self.add_identity_postal_code = identity.postal_code.clone();
        self.add_identity_country = identity.country.clone();
        self.add_identity_company = identity.company.clone();
        self.add_identity_email = identity.email.clone();
        self.add_identity_phone = identity.phone.clone();
        self.add_identity_ssn = identity.ssn.clone();
        self.add_identity_username = identity.username.clone();
        self.add_identity_passport = identity.passport_number.clone();
        self.add_identity_license = identity.license_number.clone();
        self.show_identity_form = true;
    }

    fn open_add_entry_form(&mut self) {
        self.editing_entry_id = None;
        self.add_name.clear();
        self.add_issuer.clear();
        self.add_secret.clear();
        self.show_entry_form = true;
    }

    fn open_edit_entry_form(&mut self, entry: &VaultEntry) {
        self.editing_entry_id = Some(entry.id);
        self.add_name = entry.name.clone();
        self.add_issuer = entry.issuer.clone();
        self.add_secret = entry.secret.clone();
        self.show_entry_form = true;
    }

    fn lock(&mut self) {
        self.vault = None;
        self.codes.clear();
        self.login_codes.clear();
        self.revealed_passwords.clear();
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

    fn copy_text(&mut self, text: &str, message: impl Into<String>) {
        if let Ok(mut clipboard) = arboard::Clipboard::new() {
            if clipboard.set_text(text).is_ok() {
                self.set_transient_status(message);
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
                    self.show_entry_form = false;
                    self.show_login_form = false;
                    self.show_note_form = false;
                    self.show_card_form = false;
                    self.show_identity_form = false;
                    self.editing_entry_id = None;
                    self.editing_login_id = None;
                    self.editing_note_id = None;
                    self.editing_card_id = None;
                    self.editing_identity_id = None;
                    self.import_export_password.clear();
                    self.pending_import_file = None;
                    self.pending_delete_entry = None;
                    self.pending_delete_login = None;
                    self.pending_delete_note = None;
                    self.pending_delete_card = None;
                    self.pending_delete_identity = None;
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

    fn draw_inline_errors(&self, ui: &mut egui::Ui) {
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
    }

    fn draw_status_toast(&self, ctx: &egui::Context) {
        let Some(status) = &self.status else {
            return;
        };

        const TOAST_WIDTH: f32 = 380.0;

        egui::Area::new(egui::Id::new("status_toast"))
            .anchor(egui::Align2::RIGHT_TOP, Vec2::new(-12.0, 12.0))
            .order(egui::Order::Foreground)
            .interactable(false)
            .show(ctx, |ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new(TOAST_WIDTH, 0.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        Frame::none()
                            .fill(Color32::from_rgb(24, 56, 36))
                            .rounding(Rounding::same(6.0))
                            .inner_margin(Margin::symmetric(12.0, 8.0))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(
                                    RichText::new(status.as_str())
                                        .color(Color32::from_rgb(160, 230, 180)),
                                );
                            });
                    },
                );
            });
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
                        self.draw_inline_errors(ui);
                        self.draw_toolbar(ui);
                        ui.add_space(4.0);
                    });

                egui::CentralPanel::default().show(ctx, |ui| {
                    match self.main_tab {
                        MainTab::Passwords => self.draw_login_list(ui),
                        MainTab::Authenticator => self.draw_entry_list(ui),
                    }
                });
            }
            Screen::Setup | Screen::Unlock => {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.add_space(24.0);
                        ui.set_max_width(FORM_MAX_WIDTH);
                        ui.heading("USB OTP");
                        ui.add_space(12.0);
                        self.draw_inline_errors(ui);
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
        self.draw_status_toast(ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.lock();
    }
}

impl OtpApp {
    fn draw_toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.main_tab, MainTab::Passwords, "Passwords");
            ui.selectable_value(&mut self.main_tab, MainTab::Authenticator, "Authenticator");
        });

        ui.horizontal(|ui| {
            ui.label("Search");
            let search_width = (ui.available_width() - 140.0).max(160.0);
            ui.add(
                egui::TextEdit::singleline(&mut self.search)
                    .hint_text("site, username, or account…")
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
                if ui.button("Add login…").clicked() {
                    ui.close_menu();
                    self.open_add_login_form();
                }
                if ui.button("Add secure note…").clicked() {
                    ui.close_menu();
                    self.open_add_note_form();
                }
                if ui.button("Add card…").clicked() {
                    ui.close_menu();
                    self.open_add_card_form();
                }
                if ui.button("Add identity…").clicked() {
                    ui.close_menu();
                    self.open_add_identity_form();
                }
                if ui.button("Add OTP entry…").clicked() {
                    ui.close_menu();
                    self.open_add_entry_form();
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
                RichText::new(format!(
                    "{} passwords · {} notes · {} cards · {} identities · {} authenticator",
                    vault.login_count(),
                    vault.secure_note_count(),
                    vault.card_count(),
                    vault.identity_count(),
                    vault.totp_count()
                ))
                .weak()
                .size(12.0),
            );
        }
    }

    fn draw_login_list(&mut self, ui: &mut egui::Ui) {
        let entries = self.filtered_password_rows();
        if entries.is_empty() {
            ui.vertical_centered(|ui| {
                ui.add_space(32.0);
                ui.label(RichText::new("No matching passwords, notes, cards, or identities.").weak());
            });
            return;
        }

        let list_width = ui.available_width();
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width(list_width);
                ui.set_max_width(list_width);
                ui.spacing_mut().item_spacing.y = 8.0;

                for row in entries {
                    match row {
                        PasswordRow::Login { login, code } => {
                            match draw_login_card(
                                ui,
                                &login,
                                code.as_ref(),
                                self.revealed_passwords.contains(&login.id),
                                list_width,
                            ) {
                                LoginCardAction::CopyPassword => {
                                    self.copy_text(&login.password, "Copied password");
                                }
                                LoginCardAction::CopyUsername => {
                                    self.copy_text(&login.username, "Copied username");
                                }
                                LoginCardAction::CopyTotp => {
                                    if let Some(code) = &code {
                                        self.copy_text(&code.code, format!("Copied {}", code.code));
                                    }
                                }
                                LoginCardAction::ToggleReveal => {
                                    if self.revealed_passwords.contains(&login.id) {
                                        self.revealed_passwords.remove(&login.id);
                                    } else {
                                        self.revealed_passwords.insert(login.id);
                                    }
                                }
                                LoginCardAction::Delete => {
                                    self.pending_delete_login = Some(login);
                                }
                                LoginCardAction::Edit => {
                                    self.open_edit_login_form(&login);
                                }
                                LoginCardAction::None => {}
                            }
                        }
                        PasswordRow::SecureNote(note) => {
                            match draw_secure_note_card(
                                ui,
                                &note,
                                self.revealed_passwords.contains(&note.id),
                                list_width,
                            ) {
                                NoteCardAction::Copy => {
                                    self.copy_text(&note.notes, "Copied note");
                                }
                                NoteCardAction::ToggleReveal => {
                                    if self.revealed_passwords.contains(&note.id) {
                                        self.revealed_passwords.remove(&note.id);
                                    } else {
                                        self.revealed_passwords.insert(note.id);
                                    }
                                }
                                NoteCardAction::Delete => {
                                    self.pending_delete_note = Some(note);
                                }
                                NoteCardAction::Edit => {
                                    self.open_edit_note_form(&note);
                                }
                                NoteCardAction::None => {}
                            }
                        }
                        PasswordRow::Card(card) => {
                            match draw_wallet_card(
                                ui,
                                &card,
                                self.revealed_passwords.contains(&card.id),
                                list_width,
                            ) {
                                WalletCardAction::CopyNumber => {
                                    self.copy_text(&card.number, "Copied card number");
                                }
                                WalletCardAction::CopyCvv => {
                                    self.copy_text(&card.code, "Copied security code");
                                }
                                WalletCardAction::ToggleReveal => {
                                    if self.revealed_passwords.contains(&card.id) {
                                        self.revealed_passwords.remove(&card.id);
                                    } else {
                                        self.revealed_passwords.insert(card.id);
                                    }
                                }
                                WalletCardAction::Delete => {
                                    self.pending_delete_card = Some(card);
                                }
                                WalletCardAction::Edit => {
                                    self.open_edit_card_form(&card);
                                }
                                WalletCardAction::None => {}
                            }
                        }
                        PasswordRow::Identity(identity) => {
                            match draw_identity_card(
                                ui,
                                &identity,
                                self.revealed_passwords.contains(&identity.id),
                                list_width,
                            ) {
                                IdentityCardAction::CopyEmail => {
                                    self.copy_text(&identity.email, "Copied email");
                                }
                                IdentityCardAction::CopyPhone => {
                                    self.copy_text(&identity.phone, "Copied phone");
                                }
                                IdentityCardAction::CopySsn => {
                                    self.copy_text(&identity.ssn, "Copied SSN");
                                }
                                IdentityCardAction::ToggleReveal => {
                                    if self.revealed_passwords.contains(&identity.id) {
                                        self.revealed_passwords.remove(&identity.id);
                                    } else {
                                        self.revealed_passwords.insert(identity.id);
                                    }
                                }
                                IdentityCardAction::Delete => {
                                    self.pending_delete_identity = Some(identity);
                                }
                                IdentityCardAction::Edit => {
                                    self.open_edit_identity_form(&identity);
                                }
                                IdentityCardAction::None => {}
                            }
                        }
                    }
                }
            });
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

        let list_width = ui.available_width();
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width(list_width);
                ui.set_max_width(list_width);
                ui.spacing_mut().item_spacing.y = 8.0;

                for (entry, code) in entries {
                    match draw_entry_card(ui, &entry, code.as_ref(), list_width) {
                        CardAction::Copy => {
                            if let Some(code) = &code {
                                self.copy_text(&code.code, format!("Copied {}", code.code));
                            }
                        }
                        CardAction::Delete => {
                            self.pending_delete_entry = Some(entry);
                        }
                        CardAction::Edit => {
                            self.open_edit_entry_form(&entry);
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
                    ui.label("Vault or Authenticator JSON. Enter export password if encrypted.");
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

        if self.show_login_form {
            let editing = self.editing_login_id;
            let title = if editing.is_some() {
                "Edit login"
            } else {
                "Add login"
            };
            egui::Window::new(title)
                .collapsible(false)
                .resizable(false)
                .default_width(360.0)
                .show(ctx, |ui| {
                    ui.label("Name");
                    ui.text_edit_singleline(&mut self.add_login_name);
                    ui.label("Username");
                    ui.text_edit_singleline(&mut self.add_login_username);
                    ui.label("Password");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.add_login_password)
                            .password(true)
                            .desired_width(f32::INFINITY),
                    );
                    ui.label("URL (optional)");
                    ui.text_edit_singleline(&mut self.add_login_url);
                    ui.label("Notes (optional)");
                    ui.text_edit_singleline(&mut self.add_login_notes);
                    ui.label("TOTP secret (optional)");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.add_login_totp)
                            .desired_width(f32::INFINITY),
                    );
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Save").clicked() {
                            let name = self.add_login_name.clone();
                            let username = self.add_login_username.clone();
                            let password = self.add_login_password.clone();
                            let url = self.add_login_url.clone();
                            let notes = self.add_login_notes.clone();
                            let totp = self.add_login_totp.clone();
                            let master = self.master_password.clone();
                            let vault_path = self.paths.vault_path.clone();
                            self.spawn(move || {
                                let totp_secret = if totp.is_empty() {
                                    None
                                } else {
                                    Some(totp.as_str())
                                };
                                let input = LoginInput {
                                    name: &name,
                                    username: &username,
                                    password: &password,
                                    url: &url,
                                    notes: &notes,
                                    totp_secret,
                                };
                                let result = if let Some(id) = editing {
                                    vault::update_login(&vault_path, &master, id, input)
                                } else {
                                    vault::add_login(&vault_path, &master, input)
                                };
                                match result {
                                    Ok(change) => BgResult::VaultUpdated { change },
                                    Err(e) => BgResult::Error(e.to_string()),
                                }
                            });
                            self.show_login_form = false;
                        }
                        if ui.button("Cancel").clicked() {
                            self.show_login_form = false;
                            self.editing_login_id = None;
                        }
                    });
                });
        }

        if self.show_note_form {
            let editing = self.editing_note_id;
            let title = if editing.is_some() {
                "Edit secure note"
            } else {
                "Add secure note"
            };
            egui::Window::new(title)
                .collapsible(false)
                .resizable(false)
                .default_width(360.0)
                .show(ctx, |ui| {
                    ui.label("Name");
                    ui.text_edit_singleline(&mut self.add_note_name);
                    ui.label("Notes");
                    ui.add(
                        egui::TextEdit::multiline(&mut self.add_note_body)
                            .desired_width(f32::INFINITY)
                            .desired_rows(6),
                    );
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Save").clicked() {
                            let name = self.add_note_name.clone();
                            let notes = self.add_note_body.clone();
                            let master = self.master_password.clone();
                            let vault_path = self.paths.vault_path.clone();
                            self.spawn(move || {
                                let input = SecureNoteInput {
                                    name: &name,
                                    notes: &notes,
                                };
                                let result = if let Some(id) = editing {
                                    vault::update_secure_note(&vault_path, &master, id, input)
                                } else {
                                    vault::add_secure_note(&vault_path, &master, input)
                                };
                                match result {
                                    Ok(change) => BgResult::VaultUpdated { change },
                                    Err(e) => BgResult::Error(e.to_string()),
                                }
                            });
                            self.show_note_form = false;
                        }
                        if ui.button("Cancel").clicked() {
                            self.show_note_form = false;
                            self.editing_note_id = None;
                        }
                    });
                });
        }

        if self.show_card_form {
            let editing = self.editing_card_id;
            let title = if editing.is_some() { "Edit card" } else { "Add card" };
            egui::Window::new(title)
                .collapsible(false)
                .resizable(false)
                .default_width(360.0)
                .show(ctx, |ui| {
                    ui.label("Name");
                    ui.text_edit_singleline(&mut self.add_card_name);
                    ui.label("Cardholder name");
                    ui.text_edit_singleline(&mut self.add_card_cardholder);
                    ui.label("Brand");
                    ui.text_edit_singleline(&mut self.add_card_brand);
                    ui.label("Number");
                    ui.text_edit_singleline(&mut self.add_card_number);
                    ui.horizontal(|ui| {
                        ui.label("Exp month");
                        ui.text_edit_singleline(&mut self.add_card_exp_month);
                        ui.label("Exp year");
                        ui.text_edit_singleline(&mut self.add_card_exp_year);
                    });
                    ui.label("Security code");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.add_card_code)
                            .password(true)
                            .desired_width(f32::INFINITY),
                    );
                    ui.label("Notes");
                    ui.add(
                        egui::TextEdit::multiline(&mut self.add_card_notes)
                            .desired_width(f32::INFINITY)
                            .desired_rows(3),
                    );
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Save").clicked() {
                            let name = self.add_card_name.clone();
                            let notes = self.add_card_notes.clone();
                            let cardholder = self.add_card_cardholder.clone();
                            let brand = self.add_card_brand.clone();
                            let number = self.add_card_number.clone();
                            let exp_month = self.add_card_exp_month.clone();
                            let exp_year = self.add_card_exp_year.clone();
                            let code = self.add_card_code.clone();
                            let master = self.master_password.clone();
                            let vault_path = self.paths.vault_path.clone();
                            self.spawn(move || {
                                let input = CardInput {
                                    name: &name,
                                    notes: &notes,
                                    cardholder_name: &cardholder,
                                    brand: &brand,
                                    number: &number,
                                    exp_month: &exp_month,
                                    exp_year: &exp_year,
                                    code: &code,
                                };
                                let result = if let Some(id) = editing {
                                    vault::update_card(&vault_path, &master, id, input)
                                } else {
                                    vault::add_card(&vault_path, &master, input)
                                };
                                match result {
                                    Ok(change) => BgResult::VaultUpdated { change },
                                    Err(e) => BgResult::Error(e.to_string()),
                                }
                            });
                            self.show_card_form = false;
                        }
                        if ui.button("Cancel").clicked() {
                            self.show_card_form = false;
                            self.editing_card_id = None;
                        }
                    });
                });
        }

        if self.show_identity_form {
            let editing = self.editing_identity_id;
            let title = if editing.is_some() {
                "Edit identity"
            } else {
                "Add identity"
            };
            egui::Window::new(title)
                .collapsible(false)
                .resizable(true)
                .default_width(380.0)
                .default_height(480.0)
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        ui.label("Name");
                        ui.text_edit_singleline(&mut self.add_identity_name);
                        ui.label("Title");
                        ui.text_edit_singleline(&mut self.add_identity_title);
                        ui.horizontal(|ui| {
                            ui.label("First");
                            ui.text_edit_singleline(&mut self.add_identity_first_name);
                            ui.label("Middle");
                            ui.text_edit_singleline(&mut self.add_identity_middle_name);
                            ui.label("Last");
                            ui.text_edit_singleline(&mut self.add_identity_last_name);
                        });
                        ui.label("Company");
                        ui.text_edit_singleline(&mut self.add_identity_company);
                        ui.label("Email");
                        ui.text_edit_singleline(&mut self.add_identity_email);
                        ui.label("Phone");
                        ui.text_edit_singleline(&mut self.add_identity_phone);
                        ui.label("Username");
                        ui.text_edit_singleline(&mut self.add_identity_username);
                        ui.label("Address");
                        ui.text_edit_singleline(&mut self.add_identity_address1);
                        ui.text_edit_singleline(&mut self.add_identity_address2);
                        ui.text_edit_singleline(&mut self.add_identity_address3);
                        ui.horizontal(|ui| {
                            ui.label("City");
                            ui.text_edit_singleline(&mut self.add_identity_city);
                            ui.label("State");
                            ui.text_edit_singleline(&mut self.add_identity_state);
                        });
                        ui.horizontal(|ui| {
                            ui.label("Postal");
                            ui.text_edit_singleline(&mut self.add_identity_postal_code);
                            ui.label("Country");
                            ui.text_edit_singleline(&mut self.add_identity_country);
                        });
                        ui.label("SSN");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.add_identity_ssn)
                                .password(true)
                                .desired_width(f32::INFINITY),
                        );
                        ui.label("Passport number");
                        ui.text_edit_singleline(&mut self.add_identity_passport);
                        ui.label("License number");
                        ui.text_edit_singleline(&mut self.add_identity_license);
                        ui.label("Notes");
                        ui.add(
                            egui::TextEdit::multiline(&mut self.add_identity_notes)
                                .desired_width(f32::INFINITY)
                                .desired_rows(3),
                        );
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Save").clicked() {
                            let name = self.add_identity_name.clone();
                            let notes = self.add_identity_notes.clone();
                            let title = self.add_identity_title.clone();
                            let first_name = self.add_identity_first_name.clone();
                            let middle_name = self.add_identity_middle_name.clone();
                            let last_name = self.add_identity_last_name.clone();
                            let address1 = self.add_identity_address1.clone();
                            let address2 = self.add_identity_address2.clone();
                            let address3 = self.add_identity_address3.clone();
                            let city = self.add_identity_city.clone();
                            let state = self.add_identity_state.clone();
                            let postal_code = self.add_identity_postal_code.clone();
                            let country = self.add_identity_country.clone();
                            let company = self.add_identity_company.clone();
                            let email = self.add_identity_email.clone();
                            let phone = self.add_identity_phone.clone();
                            let ssn = self.add_identity_ssn.clone();
                            let username = self.add_identity_username.clone();
                            let passport_number = self.add_identity_passport.clone();
                            let license_number = self.add_identity_license.clone();
                            let master = self.master_password.clone();
                            let vault_path = self.paths.vault_path.clone();
                            self.spawn(move || {
                                let input = IdentityInput {
                                    name: &name,
                                    notes: &notes,
                                    title: &title,
                                    first_name: &first_name,
                                    middle_name: &middle_name,
                                    last_name: &last_name,
                                    address1: &address1,
                                    address2: &address2,
                                    address3: &address3,
                                    city: &city,
                                    state: &state,
                                    postal_code: &postal_code,
                                    country: &country,
                                    company: &company,
                                    email: &email,
                                    phone: &phone,
                                    ssn: &ssn,
                                    username: &username,
                                    passport_number: &passport_number,
                                    license_number: &license_number,
                                };
                                let result = if let Some(id) = editing {
                                    vault::update_identity(&vault_path, &master, id, input)
                                } else {
                                    vault::add_identity(&vault_path, &master, input)
                                };
                                match result {
                                    Ok(change) => BgResult::VaultUpdated { change },
                                    Err(e) => BgResult::Error(e.to_string()),
                                }
                            });
                            self.show_identity_form = false;
                        }
                        if ui.button("Cancel").clicked() {
                            self.show_identity_form = false;
                            self.editing_identity_id = None;
                        }
                    });
                });
        }

        if self.show_entry_form {
            let editing = self.editing_entry_id;
            let title = if editing.is_some() {
                "Edit OTP entry"
            } else {
                "Add OTP entry"
            };
            egui::Window::new(title)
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
                                let result = if let Some(id) = editing {
                                    vault::update_entry(&vault_path, &master, id, &name, &issuer, &secret)
                                } else {
                                    vault::add_entry(&vault_path, &master, &name, &issuer, &secret)
                                };
                                match result {
                                    Ok(change) => BgResult::VaultUpdated { change },
                                    Err(e) => BgResult::Error(e.to_string()),
                                }
                            });
                            self.show_entry_form = false;
                        }
                        if ui.button("Cancel").clicked() {
                            self.show_entry_form = false;
                            self.editing_entry_id = None;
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
                                match vault::remove_item_by_id(&vault_path, &master, id) {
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

        if let Some(login) = self.pending_delete_login.clone() {
            let label = login.name.clone();
            let mut open = true;
            egui::Window::new("Remove login")
                .collapsible(false)
                .resizable(false)
                .default_width(360.0)
                .open(&mut open)
                .show(ctx, |ui| {
                    ui.label(format!("Remove \"{label}\"? This cannot be undone."));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Remove").clicked() {
                            let id = login.id;
                            let master = self.master_password.clone();
                            let vault_path = self.paths.vault_path.clone();
                            self.spawn(move || {
                                match vault::remove_item_by_id(&vault_path, &master, id) {
                                    Ok(change) => BgResult::VaultUpdated { change },
                                    Err(e) => BgResult::Error(e.to_string()),
                                }
                            });
                            self.pending_delete_login = None;
                        }
                        if ui.button("Cancel").clicked() {
                            self.pending_delete_login = None;
                        }
                    });
                });
            if !open {
                self.pending_delete_login = None;
            }
        }

        if let Some(note) = self.pending_delete_note.clone() {
            let label = note.name.clone();
            let mut open = true;
            egui::Window::new("Remove secure note")
                .collapsible(false)
                .resizable(false)
                .default_width(360.0)
                .open(&mut open)
                .show(ctx, |ui| {
                    ui.label(format!("Remove \"{label}\"? This cannot be undone."));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Remove").clicked() {
                            let id = note.id;
                            let master = self.master_password.clone();
                            let vault_path = self.paths.vault_path.clone();
                            self.spawn(move || {
                                match vault::remove_item_by_id(&vault_path, &master, id) {
                                    Ok(change) => BgResult::VaultUpdated { change },
                                    Err(e) => BgResult::Error(e.to_string()),
                                }
                            });
                            self.pending_delete_note = None;
                        }
                        if ui.button("Cancel").clicked() {
                            self.pending_delete_note = None;
                        }
                    });
                });
            if !open {
                self.pending_delete_note = None;
            }
        }

        if let Some(card) = self.pending_delete_card.clone() {
            let label = card.name.clone();
            let mut open = true;
            egui::Window::new("Remove card")
                .collapsible(false)
                .resizable(false)
                .default_width(360.0)
                .open(&mut open)
                .show(ctx, |ui| {
                    ui.label(format!("Remove \"{label}\"? This cannot be undone."));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Remove").clicked() {
                            let id = card.id;
                            let master = self.master_password.clone();
                            let vault_path = self.paths.vault_path.clone();
                            self.spawn(move || {
                                match vault::remove_item_by_id(&vault_path, &master, id) {
                                    Ok(change) => BgResult::VaultUpdated { change },
                                    Err(e) => BgResult::Error(e.to_string()),
                                }
                            });
                            self.pending_delete_card = None;
                        }
                        if ui.button("Cancel").clicked() {
                            self.pending_delete_card = None;
                        }
                    });
                });
            if !open {
                self.pending_delete_card = None;
            }
        }

        if let Some(identity) = self.pending_delete_identity.clone() {
            let label = identity.name.clone();
            let mut open = true;
            egui::Window::new("Remove identity")
                .collapsible(false)
                .resizable(false)
                .default_width(360.0)
                .open(&mut open)
                .show(ctx, |ui| {
                    ui.label(format!("Remove \"{label}\"? This cannot be undone."));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Remove").clicked() {
                            let id = identity.id;
                            let master = self.master_password.clone();
                            let vault_path = self.paths.vault_path.clone();
                            self.spawn(move || {
                                match vault::remove_item_by_id(&vault_path, &master, id) {
                                    Ok(change) => BgResult::VaultUpdated { change },
                                    Err(e) => BgResult::Error(e.to_string()),
                                }
                            });
                            self.pending_delete_identity = None;
                        }
                        if ui.button("Cancel").clicked() {
                            self.pending_delete_identity = None;
                        }
                    });
                });
            if !open {
                self.pending_delete_identity = None;
            }
        }
    }
}

enum PasswordRow {
    Login {
        login: LoginEntry,
        code: Option<TotpCode>,
    },
    SecureNote(SecureNoteEntry),
    Card(CardEntry),
    Identity(IdentityEntry),
}

impl PasswordRow {
    fn sort_key(&self) -> String {
        match self {
            PasswordRow::Login { login, .. } => login.name.to_lowercase(),
            PasswordRow::SecureNote(note) => note.name.to_lowercase(),
            PasswordRow::Card(card) => card.name.to_lowercase(),
            PasswordRow::Identity(identity) => identity.name.to_lowercase(),
        }
    }
}

enum CardAction {
    None,
    Copy,
    Edit,
    Delete,
}

enum LoginCardAction {
    None,
    CopyPassword,
    CopyUsername,
    CopyTotp,
    ToggleReveal,
    Edit,
    Delete,
}

enum NoteCardAction {
    None,
    Copy,
    ToggleReveal,
    Edit,
    Delete,
}

enum WalletCardAction {
    None,
    CopyNumber,
    CopyCvv,
    ToggleReveal,
    Edit,
    Delete,
}

enum IdentityCardAction {
    None,
    CopyEmail,
    CopyPhone,
    CopySsn,
    ToggleReveal,
    Edit,
    Delete,
}

fn draw_secure_note_card(
    ui: &mut egui::Ui,
    note: &SecureNoteEntry,
    revealed: bool,
    list_width: f32,
) -> NoteCardAction {
    let mut action = NoteCardAction::None;
    Frame::group(ui.style())
        .rounding(Rounding::same(8.0))
        .inner_margin(Margin::same(CARD_INNER_MARGIN))
        .show(ui, |ui| {
            let content_width = list_width - CARD_INNER_MARGIN * 2.0;
            ui.set_width(list_width);
            ui.set_max_width(list_width);

            ui.horizontal_top(|ui| {
                ui.set_width(content_width);
                ui.vertical(|ui| {
                    ui.label(RichText::new(&note.name).strong().size(16.0));
                    ui.label(RichText::new("Secure note").weak().size(11.0));
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                    if lucide_button_tinted(ui, LUCIDE_TRASH, "Remove", TRASH_TINT).clicked() {
                        action = NoteCardAction::Delete;
                    }
                    if lucide_button(ui, LUCIDE_PENCIL, "Edit note").clicked() {
                        action = NoteCardAction::Edit;
                    }
                });
            });

            ui.add_space(6.0);
            let icon_strip_width = CARD_ICON_SIZE * 2.0 + ui.spacing().item_spacing.x;
            let text_width = (content_width - icon_strip_width - CARD_ICON_GAP).max(48.0);
            ui.horizontal_top(|ui| {
                ui.set_width(content_width);
                ui.add_sized(
                    [text_width, 0.0],
                    egui::Label::new(RichText::new(if revealed {
                        note.notes.as_str()
                    } else {
                        "••••••••"
                    }))
                    .wrap(),
                );
                ui.add_space(CARD_ICON_GAP);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                    ui.set_width(icon_strip_width);
                    if lucide_button(ui, LUCIDE_COPY, "Copy note").clicked() {
                        action = NoteCardAction::Copy;
                    }
                    let eye_icon = if revealed { LUCIDE_EYE_OFF } else { LUCIDE_EYE };
                    let eye_label = if revealed { "Hide note" } else { "Show note" };
                    if lucide_button(ui, eye_icon, eye_label).clicked() {
                        action = NoteCardAction::ToggleReveal;
                    }
                });
            });
        });
    action
}

fn draw_wallet_card(
    ui: &mut egui::Ui,
    card: &CardEntry,
    revealed: bool,
    list_width: f32,
) -> WalletCardAction {
    let mut action = WalletCardAction::None;
    Frame::group(ui.style())
        .rounding(Rounding::same(8.0))
        .inner_margin(Margin::same(CARD_INNER_MARGIN))
        .show(ui, |ui| {
            let content_width = list_width - CARD_INNER_MARGIN * 2.0;
            ui.set_width(list_width);
            ui.set_max_width(list_width);

            ui.horizontal_top(|ui| {
                ui.set_width(content_width);
                ui.vertical(|ui| {
                    ui.label(RichText::new(&card.name).strong().size(16.0));
                    let subtitle = [
                        card.brand.as_str(),
                        card.cardholder_name.as_str(),
                        card.expiry_label().as_str(),
                    ]
                    .iter()
                    .filter(|s| !s.is_empty())
                    .copied()
                    .collect::<Vec<_>>()
                    .join(" · ");
                    if !subtitle.is_empty() {
                        ui.label(RichText::new(subtitle).weak().size(11.0));
                    }
                    ui.label(RichText::new("Card").weak().size(11.0));
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                    if lucide_button_tinted(ui, LUCIDE_TRASH, "Remove", TRASH_TINT).clicked() {
                        action = WalletCardAction::Delete;
                    }
                    if lucide_button(ui, LUCIDE_PENCIL, "Edit card").clicked() {
                        action = WalletCardAction::Edit;
                    }
                });
            });

            ui.add_space(6.0);
            let icon_strip_width = CARD_ICON_SIZE * 3.0 + ui.spacing().item_spacing.x * 2.0;
            let text_width = (content_width - icon_strip_width - CARD_ICON_GAP).max(48.0);
            let masked = card.masked_number();
            let number_label = if revealed {
                card.number.as_str()
            } else {
                masked.as_str()
            };
            ui.horizontal_top(|ui| {
                ui.set_width(content_width);
                ui.add_sized(
                    [text_width, 0.0],
                    egui::Label::new(RichText::new(number_label).monospace()).wrap(),
                );
                ui.add_space(CARD_ICON_GAP);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                    ui.set_width(icon_strip_width);
                    if lucide_button(ui, LUCIDE_KEY, "Copy CVV").clicked() {
                        action = WalletCardAction::CopyCvv;
                    }
                    if lucide_button(ui, LUCIDE_COPY, "Copy number").clicked() {
                        action = WalletCardAction::CopyNumber;
                    }
                    let eye_icon = if revealed { LUCIDE_EYE_OFF } else { LUCIDE_EYE };
                    let eye_label = if revealed { "Hide card" } else { "Show card" };
                    if lucide_button(ui, eye_icon, eye_label).clicked() {
                        action = WalletCardAction::ToggleReveal;
                    }
                });
            });
        });
    action
}

fn draw_identity_card(
    ui: &mut egui::Ui,
    identity: &IdentityEntry,
    revealed: bool,
    list_width: f32,
) -> IdentityCardAction {
    let mut action = IdentityCardAction::None;
    Frame::group(ui.style())
        .rounding(Rounding::same(8.0))
        .inner_margin(Margin::same(CARD_INNER_MARGIN))
        .show(ui, |ui| {
            let content_width = list_width - CARD_INNER_MARGIN * 2.0;
            ui.set_width(list_width);
            ui.set_max_width(list_width);

            ui.horizontal_top(|ui| {
                ui.set_width(content_width);
                ui.vertical(|ui| {
                    ui.label(RichText::new(&identity.name).strong().size(16.0));
                    let full_name = identity.full_name();
                    if !full_name.is_empty() {
                        ui.label(RichText::new(full_name).weak().size(12.0));
                    }
                    if !identity.email.is_empty() {
                        ui.label(RichText::new(&identity.email).weak().size(11.0));
                    }
                    if !identity.phone.is_empty() {
                        ui.label(RichText::new(&identity.phone).weak().size(11.0));
                    }
                    ui.label(RichText::new("Identity").weak().size(11.0));
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                    if lucide_button_tinted(ui, LUCIDE_TRASH, "Remove", TRASH_TINT).clicked() {
                        action = IdentityCardAction::Delete;
                    }
                    if lucide_button(ui, LUCIDE_PENCIL, "Edit identity").clicked() {
                        action = IdentityCardAction::Edit;
                    }
                });
            });

            if !identity.ssn.is_empty() {
                ui.add_space(6.0);
                let icon_strip_width = CARD_ICON_SIZE * 3.0 + ui.spacing().item_spacing.x * 2.0;
                let text_width = (content_width - icon_strip_width - CARD_ICON_GAP).max(48.0);
                ui.horizontal_top(|ui| {
                    ui.set_width(content_width);
                    ui.add_sized(
                        [text_width, 0.0],
                        egui::Label::new(RichText::new(if revealed {
                            identity.ssn.as_str()
                        } else {
                            "•••-••-••••"
                        }))
                        .wrap(),
                    );
                    ui.add_space(CARD_ICON_GAP);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                        ui.set_width(icon_strip_width);
                        if lucide_button(ui, LUCIDE_COPY, "Copy SSN").clicked() {
                            action = IdentityCardAction::CopySsn;
                        }
                        if !identity.phone.is_empty()
                            && lucide_button(ui, LUCIDE_USER, "Copy phone").clicked()
                        {
                            action = IdentityCardAction::CopyPhone;
                        }
                        if !identity.email.is_empty()
                            && lucide_button(ui, LUCIDE_USER, "Copy email").clicked()
                        {
                            action = IdentityCardAction::CopyEmail;
                        }
                        let eye_icon = if revealed { LUCIDE_EYE_OFF } else { LUCIDE_EYE };
                        let eye_label = if revealed {
                            "Hide sensitive fields"
                        } else {
                            "Show sensitive fields"
                        };
                        if lucide_button(ui, eye_icon, eye_label).clicked() {
                            action = IdentityCardAction::ToggleReveal;
                        }
                    });
                });
            }
        });
    action
}

fn draw_login_card(
    ui: &mut egui::Ui,
    login: &LoginEntry,
    code: Option<&TotpCode>,
    revealed: bool,
    list_width: f32,
) -> LoginCardAction {
    let mut action = LoginCardAction::None;
    Frame::group(ui.style())
        .rounding(Rounding::same(8.0))
        .inner_margin(Margin::same(CARD_INNER_MARGIN))
        .show(ui, |ui| {
            let content_width = list_width - CARD_INNER_MARGIN * 2.0;
            ui.set_width(list_width);
            ui.set_max_width(list_width);

            ui.horizontal_top(|ui| {
                ui.set_width(content_width);
                ui.vertical(|ui| {
                    ui.set_max_width((content_width * 0.55).max(0.0));
                    ui.label(RichText::new(&login.name).strong().size(16.0));
                    if !login.username.is_empty() {
                        ui.label(RichText::new(&login.username).weak().size(12.0));
                    }
                    if !login.url.is_empty() {
                        ui.label(RichText::new(&login.url).weak().size(11.0));
                    }
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                    if lucide_button_tinted(ui, LUCIDE_TRASH, "Remove", TRASH_TINT).clicked() {
                        action = LoginCardAction::Delete;
                    }
                    if lucide_button(ui, LUCIDE_PENCIL, "Edit login").clicked() {
                        action = LoginCardAction::Edit;
                    }
                    if let Some(code) = code {
                        if lucide_button(ui, LUCIDE_COPY, "Copy code").clicked() {
                            action = LoginCardAction::CopyTotp;
                        }
                        ui.label(
                            RichText::new(&code.code)
                                .font(FontId::new(22.0, FontFamily::Monospace))
                                .strong(),
                        );
                    }
                });
            });

            ui.add_space(6.0);
            let icon_strip_width = CARD_ICON_SIZE * 3.0 + ui.spacing().item_spacing.x * 2.0;
            let text_width =
                (content_width - icon_strip_width - CARD_ICON_GAP).max(48.0);
            ui.horizontal_top(|ui| {
                ui.set_width(content_width);
                ui.add_sized(
                    [text_width, 0.0],
                    egui::Label::new(RichText::new(if revealed {
                        login.password.as_str()
                    } else {
                        "••••••••"
                    })
                    .monospace())
                    .wrap(),
                );
                ui.add_space(CARD_ICON_GAP);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                    ui.set_width(icon_strip_width);
                    if lucide_button(ui, LUCIDE_KEY, "Copy password").clicked() {
                        action = LoginCardAction::CopyPassword;
                    }
                    if lucide_button(ui, LUCIDE_USER, "Copy username").clicked() {
                        action = LoginCardAction::CopyUsername;
                    }
                    let eye_icon = if revealed { LUCIDE_EYE_OFF } else { LUCIDE_EYE };
                    let eye_label = if revealed {
                        "Hide password"
                    } else {
                        "Show password"
                    };
                    if lucide_button(ui, eye_icon, eye_label).clicked() {
                        action = LoginCardAction::ToggleReveal;
                    }
                });
            });

            if let Some(code) = code {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.set_width(content_width);
                    ui.label(
                        RichText::new(format!("TOTP {}s", code.remaining_seconds))
                            .weak()
                            .size(11.0),
                    );
                    let progress = code.remaining_seconds as f32 / code.period as f32;
                    ui.add(ProgressBar::new(progress).desired_width(ui.available_width()));
                });
            }
        });
    action
}

fn draw_entry_card(ui: &mut egui::Ui, entry: &VaultEntry, code: Option<&TotpCode>, list_width: f32) -> CardAction {
    let mut action = CardAction::None;
    Frame::group(ui.style())
        .rounding(Rounding::same(8.0))
        .inner_margin(Margin::same(CARD_INNER_MARGIN))
        .show(ui, |ui| {
            let content_width = list_width - CARD_INNER_MARGIN * 2.0;
            ui.set_width(list_width);
            ui.set_max_width(list_width);

            ui.horizontal_top(|ui| {
                ui.set_width(content_width);
                ui.vertical(|ui| {
                    ui.set_max_width((content_width * 0.55).max(0.0));
                    ui.label(
                        RichText::new(entry.primary_label())
                            .strong()
                            .size(16.0),
                    );
                    if let Some(account) = entry.secondary_label() {
                        ui.label(RichText::new(account).weak().size(12.0));
                    }
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                    if lucide_button_tinted(ui, LUCIDE_TRASH, "Remove", TRASH_TINT).clicked() {
                        action = CardAction::Delete;
                    }
                    if lucide_button(ui, LUCIDE_PENCIL, "Edit entry").clicked() {
                        action = CardAction::Edit;
                    }
                    if let Some(code) = code {
                        if lucide_button(ui, LUCIDE_COPY, "Copy code").clicked() {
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
                    ui.set_width(content_width);
                    ui.label(
                        RichText::new(format!("{}s", code.remaining_seconds))
                            .weak()
                            .size(11.0),
                    );
                    let progress = code.remaining_seconds as f32 / code.period as f32;
                    ui.add(ProgressBar::new(progress).desired_width(ui.available_width()));
                });
            }
        });
    action
}

fn lucide_button(ui: &mut egui::Ui, image: egui::ImageSource<'static>, tooltip: &str) -> egui::Response {
    let tint = ui.style().visuals.widgets.inactive.fg_stroke.color;
    lucide_button_tinted(ui, image, tooltip, tint)
}

fn lucide_button_tinted(
    ui: &mut egui::Ui,
    image: egui::ImageSource<'static>,
    tooltip: &str,
    tint: Color32,
) -> egui::Response {
    let image = egui::Image::new(image).fit_to_exact_size(Vec2::splat(CARD_ICON_SIZE));
    ui.add(egui::ImageButton::new(image).tint(tint).frame(false))
        .on_hover_text(tooltip)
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
            egui_extras::install_image_loaders(&cc.egui_ctx);
            apply_theme(&cc.egui_ctx);
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| crate::error::AppError::Gui(e.to_string()))?;

    Ok(())
}
