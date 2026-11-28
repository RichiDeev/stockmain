// src/ui/charts.rs
//! Gráficos compactos en grises: torta con leyenda y líneas de ingresos / gastos.
//! Los ingresos van con línea continua y los gastos con línea punteada, así se distinguen
//! sin usar colores. Sólo dibuja: los datos los calcula el dominio.

use eframe::egui::{
    self, Align2, Color32, FontId, Mesh, Pos2, Rect, RichText, Sense, Shape, Stroke, Ui, Vec2,
};

use crate::domain::finance::SeriesPoint;
use crate::ui::theme;

/// Porción de una torta.
pub struct Slice {
    pub label: String,
    pub value: f64,
    /// Importe ya formateado (para la leyenda y el tooltip).
    pub amount_text: String,
}

/// Tono de gris de la porción `i` de `n`: del texto hacia el fondo.
fn shade(ui: &Ui, i: usize, n: usize) -> Color32 {
    let text = ui.visuals().text_color();
    let bg = ui.visuals().panel_fill;
    let t = if n <= 1 {
        0.0
    } else {
        0.78 * i as f32 / (n - 1) as f32
    };
    text.lerp_to_gamma(bg, t)
}

/// Torta de `size` píxeles con la leyenda a la derecha. Ignora valores ≤ 0.
pub fn pie(ui: &mut Ui, size: f32, slices: &[Slice], empty_text: &str) {
    let slices: Vec<&Slice> = slices.iter().filter(|s| s.value > 0.0).collect();
    let total: f64 = slices.iter().map(|s| s.value).sum();
    if slices.is_empty() || total <= 0.0 {
        ui.label(RichText::new(empty_text).color(theme::weak_text(ui)));
        return;
    }
    let line = theme::line_color(ui);
    let bg = ui.visuals().panel_fill;

    ui.horizontal(|ui| {
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
        let center = rect.center();
        let radius = size / 2.0 - 2.0;
        let painter = ui.painter_at(rect);
        let n = slices.len();
        let start = -std::f32::consts::FRAC_PI_2;
        let mut from = start;
        let mut bounds = Vec::with_capacity(n);
        for (i, s) in slices.iter().enumerate() {
            let sweep = (s.value / total) as f32 * std::f32::consts::TAU;
            let to = from + sweep;
            let steps = ((sweep / 0.08).ceil() as usize).max(2);
            let mut mesh = Mesh::default();
            let color = shade(ui, i, n);
            mesh.colored_vertex(center, color);
            for k in 0..=steps {
                let a = from + sweep * k as f32 / steps as f32;
                mesh.colored_vertex(center + Vec2::angled(a) * radius, color);
            }
            for k in 0..steps as u32 {
                mesh.add_triangle(0, k + 1, k + 2);
            }
            painter.add(Shape::mesh(mesh));
            if n > 1 {
                painter.line_segment(
                    [center, center + Vec2::angled(from) * radius],
                    Stroke::new(1.5, bg),
                );
            }
            bounds.push((from, to));
            from = to;
        }
        painter.circle_stroke(center, radius, Stroke::new(1.0, line));

        // Tooltip de la porción bajo el puntero.
        if let Some(p) = resp.hover_pos() {
            let d = p - center;
            if d.length() <= radius {
                let mut a = d.y.atan2(d.x);
                if a < start {
                    a += std::f32::consts::TAU;
                }
                if let Some(i) = bounds.iter().position(|(f, t)| a >= *f && a < *t) {
                    let s = slices[i];
                    resp.on_hover_text(format!(
                        "{}: {} ({:.1} %)",
                        s.label,
                        s.amount_text,
                        s.value / total * 100.0
                    ));
                }
            }
        }

        ui.add_space(8.0);
        ui.vertical(|ui| {
            for (i, s) in slices.iter().enumerate() {
                ui.horizontal(|ui| {
                    let (sw, _) = ui.allocate_exact_size(Vec2::splat(11.0), Sense::hover());
                    ui.painter().rect_filled(sw, 0.0, shade(ui, i, n));
                    ui.painter().rect_stroke(
                        sw,
                        0.0,
                        Stroke::new(1.0, line),
                        egui::StrokeKind::Inside,
                    );
                    ui.add(
                        egui::Label::new(format!(
                            "{} — {} ({:.0} %)",
                            s.label,
                            s.amount_text,
                            s.value / total * 100.0
                        ))
                        .truncate(),
                    );
                });
            }
        });
    });
}

/// Texto corto del eje Y (1.2k, 3.4M…), sin símbolo de moneda.
fn compact(v: f64) -> String {
    let a = v.abs();
    if a >= 1_000_000.0 {
        format!("{:.1}M", v / 1_000_000.0)
    } else if a >= 10_000.0 {
        format!("{:.0}k", v / 1_000.0)
    } else if a >= 1_000.0 {
        format!("{:.1}k", v / 1_000.0)
    } else {
        format!("{v:.0}")
    }
}

/// Gráfico de líneas: ingresos (continua) y gastos (punteada) por punto de la serie.
pub fn line_chart(
    ui: &mut Ui,
    height: f32,
    points: &[SeriesPoint],
    income_name: &str,
    expense_name: &str,
    money: &dyn Fn(f64) -> String,
) {
    let width = ui.available_width().max(200.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let painter = ui.painter_at(rect);
    let grid = theme::line_color(ui);
    let strong = ui.visuals().text_color();
    let weak = theme::weak_text(ui);
    let font = FontId::proportional(11.0);

    painter.rect_stroke(rect, 0.0, Stroke::new(1.0, grid), egui::StrokeKind::Inside);
    let plot = Rect::from_min_max(
        Pos2::new(rect.left() + 46.0, rect.top() + 8.0),
        Pos2::new(rect.right() - 12.0, rect.bottom() - 20.0),
    );
    let max = points
        .iter()
        .flat_map(|p| [p.income, p.expense])
        .fold(0.0_f64, f64::max);
    let max = if max > 0.0 { max } else { 1.0 };
    let n = points.len();
    let x_at = |i: usize| -> f32 {
        if n <= 1 {
            plot.center().x
        } else {
            plot.left() + plot.width() * i as f32 / (n - 1) as f32
        }
    };
    let y_at = |v: f64| -> f32 { plot.bottom() - plot.height() * (v / max) as f32 };

    for k in 0..=4 {
        let v = max * f64::from(k) / 4.0;
        let y = y_at(v);
        painter.line_segment(
            [Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)],
            Stroke::new(1.0, grid),
        );
        painter.text(
            Pos2::new(plot.left() - 4.0, y),
            Align2::RIGHT_CENTER,
            compact(v),
            font.clone(),
            weak,
        );
    }
    let step = n.div_ceil(12).max(1);
    for (i, p) in points.iter().enumerate().filter(|(i, _)| i % step == 0) {
        painter.text(
            Pos2::new(x_at(i), plot.bottom() + 4.0),
            Align2::CENTER_TOP,
            &p.label,
            font.clone(),
            weak,
        );
    }

    let income: Vec<Pos2> = points
        .iter()
        .enumerate()
        .map(|(i, p)| Pos2::new(x_at(i), y_at(p.income)))
        .collect();
    let expense: Vec<Pos2> = points
        .iter()
        .enumerate()
        .map(|(i, p)| Pos2::new(x_at(i), y_at(p.expense)))
        .collect();
    painter.extend(Shape::dashed_line(
        &expense,
        Stroke::new(2.0, weak),
        6.0,
        4.0,
    ));
    if income.len() > 1 {
        painter.add(Shape::line(income.clone(), Stroke::new(2.0, strong)));
    }
    let dots = n <= 40;
    if dots {
        for p in &income {
            painter.circle_filled(*p, 3.0, strong);
        }
        for p in &expense {
            painter.circle_stroke(*p, 3.0, Stroke::new(1.5, weak));
        }
    }

    if let Some(pos) = resp.hover_pos().filter(|_| n > 0) {
        let i = if n <= 1 {
            0
        } else {
            (((pos.x - plot.left()) / plot.width()) * (n - 1) as f32)
                .round()
                .clamp(0.0, (n - 1) as f32) as usize
        };
        painter.line_segment(
            [
                Pos2::new(x_at(i), plot.top()),
                Pos2::new(x_at(i), plot.bottom()),
            ],
            Stroke::new(1.0, weak),
        );
        let p = &points[i];
        resp.on_hover_text(format!(
            "{}\n{}: {}\n{}: {}",
            p.label,
            income_name,
            money(p.income),
            expense_name,
            money(p.expense)
        ));
    }
}
