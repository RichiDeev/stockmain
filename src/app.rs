// src/app.rs
//! Estado de la aplicación y bucle principal de eframe.

use std::time::{Duration, Instant};

use eframe::egui::{self, Frame, Margin, Panel, RichText, Stroke};

use crate::domain::AppData;
use crate::domain::finance::{self, Period};
use crate::domain::format::format_money;
use crate::domain::orders;
use crate::domain::products;
use crate::domain::settings::{Density, Theme};
use crate::i18n::{Key, Lang};
use crate::storage::{LoadStatus, Storage};
use crate::ui::calculator::CalculatorView;
use crate::ui::finance::FinanceView;
use crate::ui::images::Media;
use crate::ui::orders::OrdersView;
use crate::ui::products::ProductsView;
use crate::ui::settings::{DataAction, SettingsView};
use crate::ui::sidebar::Sidebar;
use crate::ui::stock::StockView;
use crate::ui::suppliers::SuppliersView;
use crate::ui::{Route, Section, home, theme, widgets};

/// Espera tras el último cambio antes de escribir a disco.
const SAVE_DELAY: Duration = Duration::from_millis(800);
/// Espera antes de reintentar tras un error de escritura.
const RETRY_DELAY: Duration = Duration::from_secs(5);

struct Banner {
    text: String,
    is_error: bool,
}

pub struct StockMainApp {
    storage: Storage,
    data: AppData,
    route: Route,
    settings_view: SettingsView,
    stock_view: StockView,
    products_view: ProductsView,
    orders_view: OrdersView,
    finance_view: FinanceView,
    calculator_view: CalculatorView,
    suppliers_view: SuppliersView,
    media: Media,
    sidebar: Sidebar,
    banner: Option<Banner>,
    next_save: Option<Instant>,
    last_saved: Option<String>,
    save_failed: bool,
    applied_style: Option<(Theme, Density)>,
}

impl StockMainApp {
    pub fn new() -> Self {
        let mut storage = Storage::default_location();
        let outcome = storage.load();
        let lang = outcome.data.settings.language;
        let needs_write = !matches!(outcome.status, LoadStatus::Loaded);

        let banner = match &outcome.status {
            LoadStatus::Loaded => None,
            LoadStatus::Fresh => Some(Banner {
                text: lang.t(Key::NoticeFresh).to_owned(),
                is_error: false,
            }),
            LoadStatus::Recovered {
                source,
                corrupt_copy: Some(copy),
            } => Some(Banner {
                text: lang.tf(
                    Key::NoticeRecovered,
                    &[&source.display().to_string(), &copy.display().to_string()],
                ),
                is_error: true,
            }),
            LoadStatus::Recovered {
                source,
                corrupt_copy: None,
            } => Some(Banner {
                text: lang.tf(
                    Key::NoticeRecoveredMissing,
                    &[&source.display().to_string()],
                ),
                is_error: true,
            }),
            LoadStatus::Unrecoverable {
                corrupt_copy: Some(copy),
            } => Some(Banner {
                text: lang.tf(Key::NoticeUnrecoverable, &[&copy.display().to_string()]),
                is_error: true,
            }),
            LoadStatus::Unrecoverable { corrupt_copy: None } => Some(Banner {
                text: lang.t(Key::NoticeUnrecoverableNoCopy).to_owned(),
                is_error: true,
            }),
        };

        // Si no se pudo leer el original sin tocarlo, no lo sobrescribimos al arrancar.
        let unreadable = matches!(
            outcome.status,
            LoadStatus::Unrecoverable { corrupt_copy: None }
        );

        let media = Media::new(storage.images_dir());

        Self {
            storage,
            data: outcome.data,
            route: Route::Home,
            settings_view: SettingsView::default(),
            stock_view: StockView::default(),
            products_view: ProductsView::default(),
            orders_view: OrdersView::default(),
            finance_view: FinanceView::default(),
            calculator_view: CalculatorView::default(),
            suppliers_view: SuppliersView::default(),
            media,
            sidebar: Sidebar::default(),
            banner,
            next_save: (needs_write && !unreadable).then(Instant::now),
            last_saved: None,
            save_failed: false,
            applied_style: None,
        }
    }

    fn lang(&self) -> Lang {
        self.data.settings.language
    }

    fn schedule_save(&mut self) {
        self.next_save = Some(Instant::now() + SAVE_DELAY);
    }

    fn flush(&mut self) {
        match self.storage.save(&self.data) {
            Ok(()) => {
                self.next_save = None;
                self.save_failed = false;
                self.last_saved = Some(chrono::Local::now().format("%H:%M:%S").to_string());
            }
            Err(e) => {
                self.save_failed = true;
                self.next_save = Some(Instant::now() + RETRY_DELAY);
                self.banner = Some(Banner {
                    text: self.lang().tf(Key::MsgSaveError, &[&e.to_string()]),
                    is_error: true,
                });
            }
        }
    }

    fn handle_action(&mut self, action: DataAction) {
        let lang = self.lang();
        match action {
            DataAction::OpenFolder => {
                if let Err(e) = open_folder(self.storage.dir()) {
                    self.banner = Some(Banner {
                        text: lang.tf(Key::MsgOpenFolderError, &[&e.to_string()]),
                        is_error: true,
                    });
                }
            }
            DataAction::BackupNow => match self.storage.backup_now(&self.data) {
                Ok(path) => {
                    self.next_save = None;
                    self.last_saved = Some(chrono::Local::now().format("%H:%M:%S").to_string());
                    self.banner = Some(Banner {
                        text: lang.tf(Key::MsgBackupCreated, &[&file_name(&path)]),
                        is_error: false,
                    });
                }
                Err(e) => {
                    self.banner = Some(Banner {
                        text: lang.tf(Key::MsgBackupError, &[&e.to_string()]),
                        is_error: true,
                    });
                }
            },
            DataAction::Restore(path) => {
                // Guarda primero el estado actual: la restauración también es reversible.
                if let Err(e) = self.storage.backup_now(&self.data) {
                    self.banner = Some(Banner {
                        text: lang.tf(Key::MsgRestoreError, &[&e.to_string()]),
                        is_error: true,
                    });
                    return;
                }
                match self.storage.read_backup(&path) {
                    Ok(restored) => {
                        self.data = restored;
                        self.applied_style = None;
                        self.media.clear();
                        self.flush();
                        let lang = self.lang();
                        if !self.save_failed {
                            self.banner = Some(Banner {
                                text: lang.tf(Key::MsgRestored, &[&file_name(&path)]),
                                is_error: false,
                            });
                        }
                    }
                    Err(e) => {
                        self.banner = Some(Banner {
                            text: lang.tf(Key::MsgRestoreError, &[&e.to_string()]),
                            is_error: true,
                        });
                    }
                }
            }
        }
    }

    fn banner_ui(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang();
        let Some(banner) = &self.banner else { return };
        let mut dismiss = false;
        let border = if banner.is_error {
            theme::strong_line(ui)
        } else {
            theme::line_color(ui)
        };
        let width = if banner.is_error { 2.0 } else { 1.0 };
        Panel::top("banner")
            .frame(
                Frame::new()
                    .fill(ui.visuals().extreme_bg_color)
                    .stroke(Stroke::new(width, border))
                    .inner_margin(Margin::symmetric(12, 8)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let prefix = if banner.is_error { "[!] " } else { "" };
                    ui.label(RichText::new(format!("{prefix}{}", banner.text)).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(lang.t(Key::BtnDismiss)).clicked() {
                            dismiss = true;
                        }
                    });
                });
            });
        if dismiss {
            self.banner = None;
        }
    }
}

fn file_name(path: &std::path::Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Abre la carpeta en el explorador del sistema.
fn open_folder(dir: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    #[cfg(target_os = "windows")]
    let program = "explorer";
    #[cfg(target_os = "macos")]
    let program = "open";
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let program = "xdg-open";
    std::process::Command::new(program)
        .arg(dir)
        .spawn()
        .map(|_| ())
}

impl eframe::App for StockMainApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        // Tema y densidad (sólo al cambiar).
        let style = (self.data.settings.theme, self.data.settings.density);
        if self.applied_style != Some(style) {
            egui_extras::install_image_loaders(&ctx);
            theme::apply(&ctx, style.0, style.1);
            self.applied_style = Some(style);
        }

        // Guardado diferido.
        if let Some(at) = self.next_save {
            let now = Instant::now();
            if now >= at {
                self.flush();
            }
            if let Some(at) = self.next_save {
                ctx.request_repaint_after(at.saturating_duration_since(Instant::now()));
            }
        }

        let lang = self.lang();

        self.banner_ui(ui);

        Panel::bottom("status")
            .frame(
                Frame::new()
                    .fill(ui.visuals().panel_fill)
                    .inner_margin(Margin::symmetric(12, 4)),
            )
            .show(ui, |ui| {
                let text = if self.save_failed {
                    lang.t(Key::StatusError).to_owned()
                } else if self.next_save.is_some() {
                    lang.t(Key::StatusPending).to_owned()
                } else if let Some(t) = &self.last_saved {
                    lang.tf(Key::StatusSaved, &[t])
                } else {
                    lang.t(Key::StatusReady).to_owned()
                };
                widgets::note(ui, &text);
            });

        let density = self.data.settings.density;
        if let Some(next) = self.sidebar.show(ui, lang, self.route, density) {
            self.route = next;
        }

        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(ui.visuals().window_fill)
                    .inner_margin(Margin::same(16)),
            )
            .show(ui, |ui| match self.route {
                Route::Home => {
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let today = chrono::Local::now().date_naive();
                            let month = Period::Month(
                                chrono::Datelike::year(&today),
                                chrono::Datelike::month(&today),
                            );
                            let net =
                                finance::summarize(&self.data.finance, &self.data.orders, month)
                                    .net();
                            let summary = home::Summary {
                                month_net: format_money(
                                    net,
                                    &self.data.settings.currency,
                                    &self.data.settings.number_format,
                                ),
                                stock_items: self.data.stock.len(),
                                products: self.data.products.len(),
                                orders: self.data.orders.len(),
                                suppliers: self.data.suppliers.len(),
                                scenarios: self.data.scenarios.len(),
                            };
                            if let Some(next) = home::show(ui, lang, density, &summary) {
                                self.route = next;
                            }
                        });
                }
                Route::Section(Section::Stock) => {
                    let before: Vec<u32> = self.data.stock.iter().map(|i| i.number).collect();
                    let changed = self.stock_view.show(
                        ui,
                        lang,
                        &self.data.settings,
                        &mut self.media,
                        &mut self.data.view_modes.stock,
                        &mut self.data.stock,
                        &mut self.data.finance,
                    );
                    if changed {
                        // Si un elemento cambió de número, los productos siguen apuntando a él.
                        let after: Vec<u32> = self.data.stock.iter().map(|i| i.number).collect();
                        if let Some((old, new)) = products::detect_renumber(&before, &after) {
                            products::remap_supply_number(&mut self.data.products, old, new);
                            orders::remap_consumed(&mut self.data.orders, old, new);
                        }
                        self.schedule_save();
                    }
                }
                Route::Section(Section::Products) => {
                    let changed = self.products_view.show(
                        ui,
                        lang,
                        &self.data.settings,
                        &self.data.stock,
                        &mut self.media,
                        &mut self.data.view_modes.products,
                        &mut self.data.products,
                    );
                    if changed {
                        self.schedule_save();
                    }
                }
                Route::Section(Section::Finance) => {
                    let changed = self.finance_view.show(
                        ui,
                        lang,
                        &self.data.settings,
                        &self.data.orders,
                        &self.data.products,
                        &self.data.stock,
                        &mut self.data.finance,
                    );
                    if changed {
                        self.schedule_save();
                    }
                }
                Route::Section(Section::Orders) => {
                    let changed = self.orders_view.show(
                        ui,
                        lang,
                        &self.data.settings,
                        &self.data.products,
                        &mut self.data.stock,
                        &mut self.data.finance,
                        &mut self.data.view_modes.orders,
                        &mut self.data.orders,
                        &mut self.data.order_layout,
                    );
                    if changed {
                        self.schedule_save();
                    }
                }
                Route::Section(Section::Calculator) => {
                    let changed = self.calculator_view.show(
                        ui,
                        lang,
                        &self.data.settings,
                        &self.data.stock,
                        &self.data.products,
                        &mut self.data.scenarios,
                    );
                    if changed {
                        self.schedule_save();
                    }
                }
                Route::Section(Section::Suppliers) => {
                    let changed = self.suppliers_view.show(
                        ui,
                        lang,
                        &self.data.settings,
                        &mut self.data.suppliers,
                    );
                    if changed {
                        self.schedule_save();
                    }
                }
                Route::Settings => {
                    let out =
                        self.settings_view
                            .show(ui, lang, &mut self.data.settings, &self.storage);
                    if out.changed {
                        self.data.settings.sanitize();
                        self.schedule_save();
                    }
                    if let Some(action) = out.action {
                        self.handle_action(action);
                    }
                }
            });
    }

    fn on_exit(&mut self) {
        if self.next_save.is_some() {
            self.flush();
        }
    }
}
