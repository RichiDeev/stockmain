// src/ui/images.rs
//! Piezas visuales compartidas por Stock y Productos: fotos de carátula (caché de
//! texturas, selector de archivo, marcador sobrio si falta), selector de vista y
//! cuadrícula de mosaicos.

use std::collections::HashMap;
use std::path::PathBuf;

use eframe::egui::{
    self, Color32, ColorImage, Context, Frame, Margin, Rect, RichText, Sense, Stroke, StrokeKind,
    TextureHandle, TextureOptions, Ui, Vec2,
};

use crate::domain::ViewMode;
use crate::i18n::{Key, Lang};
use crate::storage::{self, ImageError};
use crate::ui::{theme, widgets};

const GAP: f32 = 12.0;
const TILE_MIN_WIDTH: f32 = 250.0;
const TILE_MARGIN: f32 = 10.0;

/// Acceso a las fotos: carpeta de imágenes + caché de texturas.
/// Las fotos que no se pueden leer se recuerdan como "faltantes" (sin reintentar cada frame).
pub struct Media {
    dir: PathBuf,
    cache: HashMap<String, Option<TextureHandle>>,
}

impl Media {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            cache: HashMap::new(),
        }
    }

    /// Olvida las texturas cargadas (por ejemplo, tras restaurar un respaldo).
    pub fn clear(&mut self) {
        self.cache.clear();
    }

    fn texture(&mut self, ctx: &Context, name: &str) -> Option<&TextureHandle> {
        if name.is_empty() {
            return None;
        }
        if !self.cache.contains_key(name) {
            let tex = storage::read_image_rgba(&self.dir.join(name))
                .ok()
                .map(|(w, h, px)| {
                    ctx.load_texture(
                        format!("cover/{name}"),
                        ColorImage::from_rgba_unmultiplied([w, h], &px),
                        TextureOptions::LINEAR,
                    )
                });
            self.cache.insert(name.to_owned(), tex);
        }
        self.cache.get(name).and_then(|t| t.as_ref())
    }

    /// Dibuja la foto dentro de un recuadro de `size` (sin deformarla). Si no hay foto o el
    /// archivo no existe, dibuja un marcador gris con una cruz. Devuelve `true` si mostró la foto.
    pub fn show(&mut self, ui: &mut Ui, name: &str, size: Vec2) -> bool {
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let ctx = ui.ctx().clone();
        let line = theme::line_color(ui);
        let weak = theme::weak_text(ui);
        let bg = ui.visuals().extreme_bg_color;
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, bg);

        let shown = match self.texture(&ctx, name) {
            Some(tex) => {
                let tex_size = tex.size_vec2();
                let scale = (rect.width() / tex_size.x).min(rect.height() / tex_size.y);
                let fit = Rect::from_center_size(rect.center(), tex_size * scale);
                painter.image(
                    tex.id(),
                    fit,
                    Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
                true
            }
            None => {
                let inner = rect.shrink((rect.width().min(rect.height()) * 0.28).max(4.0));
                let stroke = Stroke::new(1.0, weak);
                painter.line_segment([inner.left_top(), inner.right_bottom()], stroke);
                painter.line_segment([inner.right_top(), inner.left_bottom()], stroke);
                false
            }
        };
        painter.rect_stroke(rect, 0.0, Stroke::new(1.0, line), StrokeKind::Inside);
        shown
    }

    /// Abre el diálogo de archivos y, si se eligió una foto, la importa.
    /// `Ok(None)` = el usuario canceló.
    pub fn pick_and_import(&self, lang: Lang) -> Result<Option<String>, ImageError> {
        let picked = rfd::FileDialog::new()
            .set_title(lang.t(Key::ImgDialogTitle))
            .add_filter(lang.t(Key::ImgFilterName), storage::image_extensions())
            .pick_file();
        match picked {
            Some(path) => storage::import_image(&self.dir, &path).map(Some),
            None => Ok(None),
        }
    }
}

pub fn image_error_key(e: &ImageError) -> Key {
    match e {
        ImageError::Unsupported => Key::ErrImgUnsupported,
        ImageError::TooLarge => Key::ErrImgTooLarge,
        ImageError::Decode(_) => Key::ErrImgDecode,
        ImageError::Io(_) => Key::ErrImgIo,
    }
}

/// Bloque de edición de la foto dentro de un formulario.
pub fn image_editor(
    ui: &mut Ui,
    lang: Lang,
    media: &mut Media,
    image: &mut String,
    error: &mut Option<ImageError>,
) {
    ui.horizontal_top(|ui| {
        let shown = media.show(ui, image, Vec2::splat(96.0));
        ui.vertical(|ui| {
            ui.label(RichText::new(lang.t(Key::ImgTitle)).strong());
            ui.horizontal(|ui| {
                let label = if image.is_empty() {
                    Key::ImgChoose
                } else {
                    Key::ImgChange
                };
                if ui.button(lang.t(label)).clicked() {
                    match media.pick_and_import(lang) {
                        Ok(Some(name)) => {
                            *image = name;
                            *error = None;
                        }
                        Ok(None) => {}
                        Err(e) => *error = Some(e),
                    }
                }
                if !image.is_empty() && ui.button(lang.t(Key::ImgRemove)).clicked() {
                    image.clear();
                    *error = None;
                }
            });
            if image.is_empty() {
                widgets::note(ui, lang.t(Key::ImgNone));
            } else if !shown {
                ui.label(RichText::new(format!("[!] {}", lang.t(Key::ImgMissing))).strong());
            }
            if let Some(e) = error.as_ref() {
                ui.label(RichText::new(format!("[!] {}", lang.t(image_error_key(e)))).strong());
            }
            widgets::note(ui, lang.t(Key::ImgHint));
        });
    });
}

/// Selector Detalle / Mosaicos. Devuelve `true` si cambió la vista.
pub fn view_selector(ui: &mut Ui, lang: Lang, mode: &mut ViewMode) -> bool {
    let before = *mode;
    ui.label(RichText::new(lang.t(Key::ViewLabel)).color(theme::weak_text(ui)));
    ui.selectable_value(mode, ViewMode::Detail, lang.t(Key::ViewDetail));
    ui.selectable_value(mode, ViewMode::Tiles, lang.t(Key::ViewTiles));
    *mode != before
}

/// Cuadrícula de mosaicos: reparte `count` tarjetas según el ancho disponible.
/// `card` recibe el índice y el ancho interior utilizable.
pub fn tile_grid(ui: &mut Ui, count: usize, mut card: impl FnMut(&mut Ui, usize, f32)) {
    let avail = ui.available_width();
    let cols = (((avail + GAP) / (TILE_MIN_WIDTH + GAP)).floor() as usize).clamp(1, 6);
    let width = ((avail - GAP * (cols as f32 - 1.0)) / cols as f32).max(160.0);
    ui.spacing_mut().item_spacing = Vec2::splat(GAP);

    let mut next = 0;
    while next < count {
        ui.horizontal_top(|ui| {
            for _ in 0..cols {
                if next >= count {
                    break;
                }
                let idx = next;
                next += 1;
                ui.allocate_ui_with_layout(
                    Vec2::new(width, 1.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        Frame::new()
                            .fill(ui.visuals().extreme_bg_color)
                            .stroke(Stroke::new(1.0, theme::line_color(ui)))
                            .inner_margin(Margin::same(TILE_MARGIN as i8))
                            .show(ui, |ui| {
                                let inner = width - TILE_MARGIN * 2.0 - 2.0;
                                ui.set_width(inner);
                                card(ui, idx, inner);
                            });
                    },
                );
            }
        });
    }
}
