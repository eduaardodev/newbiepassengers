//! The bus seen from above, with its front to the right.

use eframe::egui::{self, Color32, Pos2, Stroke};
use newbie_core::cabin::PassPos;

use crate::lang::Lang;

pub const STANDING: Color32 = Color32::from_rgb(90, 160, 235);
pub const ADDED: Color32 = Color32::from_rgb(90, 210, 110);
const SEATED: Color32 = Color32::from_gray(130);

/// Floors this far apart are decks of a double-decker, drawn one by one.
const DECK_HEIGHT: f64 = 1.6;

fn floor(spot: &PassPos) -> f64 {
    spot.z - spot.seat_height
}

pub fn show(ui: &mut egui::Ui, lang: Lang, spots: &[PassPos], added: &[PassPos]) {
    if spots.is_empty() {
        return;
    }
    ui.horizontal(|ui| {
        for (color, label) in [
            (SEATED, lang.t("■ seated", "■ sentados")),
            (STANDING, lang.t("● standing", "● em pé")),
            (ADDED, lang.t("● new", "● novos")),
        ] {
            ui.colored_label(color, label);
        }
        ui.weak(lang.t("front of the bus →", "frente do ônibus →"));
    });

    let lowest = spots.iter().map(floor).fold(f64::INFINITY, f64::min);
    let upper = |s: &PassPos| floor(s) > lowest + DECK_HEIGHT;
    for deck in [true, false] {
        if spots.iter().any(|s| upper(s) == deck) {
            let on = |s: &&PassPos| upper(s) == deck;
            draw(ui, spots, spots.iter().filter(on), added.iter().filter(on));
        }
    }
}

/// `all` fixes the scale, so that both decks line up.
fn draw<'a>(
    ui: &mut egui::Ui,
    all: &[PassPos],
    spots: impl Iterator<Item = &'a PassPos>,
    added: impl Iterator<Item = &'a PassPos>,
) {
    let span = |value: fn(&PassPos) -> f64| {
        all.iter()
            .map(value)
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), v| {
                (low.min(v), high.max(v))
            })
    };
    let (back, front) = span(|s| s.y);
    let (left, right) = span(|s| s.x);
    const MARGIN: f64 = 0.4;
    let length = (front - back + 2.0 * MARGIN) as f32;
    let width = (right - left + 2.0 * MARGIN) as f32;
    let scale = (ui.available_width() / length).min(110.0);
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(length * scale, width * scale),
        egui::Sense::hover(),
    );
    let painter = ui.painter_at(rect);
    painter.rect_stroke(
        rect,
        8.0,
        Stroke::new(1.0, ui.visuals().weak_text_color()),
        egui::StrokeKind::Inside,
    );
    // Forward is screen right, so the bus's right-hand side is screen down.
    let at = |s: &PassPos| -> Pos2 {
        rect.min + egui::vec2((s.y - back + MARGIN) as f32, (s.x - left + MARGIN) as f32) * scale
    };
    let radius = 0.11 * scale;
    for spot in spots {
        if spot.is_standing() {
            painter.circle_filled(at(spot), radius, STANDING);
        } else {
            let square = egui::Rect::from_center_size(at(spot), egui::Vec2::splat(radius * 2.0));
            painter.rect_filled(square, 2.0, SEATED);
        }
    }
    for spot in added {
        painter.circle_filled(at(spot), radius, ADDED);
    }
}
