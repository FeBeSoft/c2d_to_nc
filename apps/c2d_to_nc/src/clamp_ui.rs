//! Panneau « Zones de bridage » : débit à préparer (saisie et cotes) et schéma vu de dessus avec
//! deux zones seulement, libre ou usinage / passage. Rien ici ne modifie les fichiers .nc.

use eframe::egui::{self, Align2, Color32, CornerRadius, Pos2, Rect, RichText, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use makercraft_cam::analysis::fr;
use makercraft_cam::ext::{Check, Level};

use crate::icons::{self, Small};
use crate::marges::Marges;
use crate::theme::Palette;
use crate::widgets::{self, alpha, bold, mix, regular};
use crate::{Loaded, check_line, panel_title};

/// Accepte la virgule ou le point.
fn parse_mm(s: &str) -> Option<f64> {
    s.trim().replace(',', ".").parse().ok()
}

/// Champ « libellé au-dessus, valeur en mm » ; renvoie vrai si la valeur a changé.
fn field(ui: &mut Ui, label: &str, value: &mut f64, min: f64, width: f32, pal: &Palette) -> bool {
    ui.vertical(|ui| {
        ui.set_width(width);
        ui.spacing_mut().item_spacing.y = 4.0;
        let name = ui.label(RichText::new(label).size(12.0).color(pal.weak));
        let v = ui.visuals_mut();
        v.extreme_bg_color = pal.pill;
        for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active] {
            w.weak_bg_fill = pal.pill;
            w.bg_stroke = Stroke::new(1.0, pal.pill_line);
            w.corner_radius = CornerRadius::same(8);
        }
        v.widgets.hovered.bg_stroke.color = pal.accent;
        v.widgets.active.bg_stroke.color = pal.accent;
        ui.style_mut().override_font_id = Some(regular(14.0));
        let edit =
            egui::DragValue::new(value).range(min..=min + 2000.0).speed(0.5).max_decimals(2).custom_formatter(|n, _| fr(n)).custom_parser(parse_mm);
        ui.add_sized(vec2(width, 34.0), edit).labelled_by(name.id).on_hover_text("Saisir une valeur ou glisser à la souris").changed()
    })
    .inner
}

fn lock_button(ui: &mut Ui, linked: bool, pal: &Palette) -> bool {
    // aligné sur le bas des champs voisins (libellé au-dessus)
    let (r, _) = ui.allocate_exact_size(vec2(34.0, 54.0), Sense::hover());
    let r = Rect::from_min_max(pos2(r.left(), r.bottom() - 34.0), r.max);
    let label = if linked { "Marges liées (cliquer pour les délier)" } else { "Marges indépendantes (cliquer pour les lier)" };
    let resp = widgets::hit(ui, r, label, true);
    let (bg, line, fg) = if linked { (pal.accent_pill_bg, pal.accent, pal.accent_text) } else { (pal.pill, pal.pill_line, pal.weak) };
    let p = ui.painter();
    p.rect_filled(r, CornerRadius::same(8), bg);
    p.rect_stroke(r, CornerRadius::same(8), Stroke::new(1.0, if resp.hovered() { pal.accent } else { line }), StrokeKind::Inside);
    icons::small(p, Rect::from_center_size(r.center(), vec2(18.0, 18.0)), if linked { Small::Lock } else { Small::Unlock }, fg);
    let clicked = resp.clicked();
    resp.on_hover_text(label);
    clicked
}

/// Ligne de cote de `a` à `b` (horizontale ou verticale). Si le texte ne tient pas entre les
/// deux traits, il passe à l'extérieur du côté `out` (-1 : gauche ou haut, +1 : droite ou bas).
fn dimension(p: &egui::Painter, a: Pos2, b: Pos2, text: &str, color: Color32, out: f32, pal: &Palette) {
    let line = Stroke::new(1.0, pal.weak);
    let horizontal = (a.y - b.y).abs() < 0.01;
    let tick = if horizontal { vec2(0.0, 6.0) } else { vec2(6.0, 0.0) };
    p.line_segment([a, b], line);
    for q in [a, b] {
        p.line_segment([q - tick, q + tick], line);
    }
    let font = regular(12.0);
    let size = p.layout_no_wrap(text.to_owned(), font.clone(), color).size() + if horizontal { vec2(8.0, 0.0) } else { vec2(4.0, 2.0) };
    let (len, need) = if horizontal { ((b.x - a.x).abs(), size.x) } else { ((b.y - a.y).abs(), size.y) };
    let mut c = a + (b - a) * 0.5;
    if len < need + 8.0 {
        let shift = out * (len / 2.0 + need / 2.0 + 2.0);
        c += if horizontal { vec2(shift, 0.0) } else { vec2(0.0, shift) };
    } else {
        p.rect_filled(Rect::from_center_size(c, size), CornerRadius::ZERO, pal.card);
    }
    p.text(c, Align2::CENTER_CENTER, text, font, color);
}

/// Phrase avec des passages en gras.
fn sentence(ui: &mut Ui, parts: &[(&str, bool)], pal: &Palette) {
    let mut job = egui::text::LayoutJob::default();
    for (text, strong) in parts {
        let font = if *strong { bold(13.0) } else { regular(13.0) };
        job.append(text, 0.0, egui::TextFormat { font_id: font, color: if *strong { pal.text } else { pal.icon }, ..Default::default() });
    }
    ui.add(egui::Label::new(job).wrap());
}

fn legend(ui: &mut Ui, text: &str, pal: &Palette, symbol: impl Fn(&egui::Painter, Rect)) {
    let font = regular(13.0);
    let tw = widgets::text_width(ui.painter(), text, &font);
    let (r, _) = ui.allocate_exact_size(vec2(20.0 + tw, 18.0), Sense::hover());
    let p = ui.painter();
    symbol(p, Rect::from_min_size(pos2(r.left(), r.center().y - 6.0), vec2(14.0, 12.0)));
    p.text(pos2(r.left() + 20.0, r.center().y), Align2::LEFT_CENTER, text, font, pal.text);
}

fn dashed(p: &egui::Painter, r: Rect, stroke: Stroke) {
    p.extend(Shape::dashed_line(&[r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()], stroke, 6.0, 4.0));
}

/// Distance (mm) dont l'outil sort du débit choisi, en X ou en Y (0 s'il reste dedans).
fn overflow(l: &Loaded, m: &Marges) -> f64 {
    let Some((lo, hi)) = l.occupied else { return 0.0 };
    let (w, h, _) = l.clamp.stock;
    let out = (-m.h - lo.x).max(hi.x - w - m.h).max(-m.v - lo.y).max(hi.y - h - m.v);
    // sous une cellule de la grille, l'écart n'est pas significatif
    if out > l.clamp.cell { out } else { 0.0 }
}

/// `height` : hauteur visible du panneau, que le schéma remplit.
pub fn clamp_panel(ui: &mut Ui, l: &Loaded, m: &mut Marges, pal: &Palette, height: f32) {
    let top = ui.cursor().top();
    panel_title(ui, "Zones de bridage", "tous les fichiers · les .nc ne changent pas", pal);
    let (w, h, t) = l.clamp.stock;

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let mut length = w + 2.0 * m.h;
        if field(ui, "Longueur X (mm)", &mut length, w, 96.0, pal) {
            m.set_longueur(length, w);
        }
        let mut width = h + 2.0 * m.v;
        if field(ui, "Largeur Y (mm)", &mut width, h, 96.0, pal) {
            m.set_largeur(width, h);
        }
        ui.add_space(8.0);
        let mut mh = m.h;
        if field(ui, "Marge H (mm)", &mut mh, 0.0, 80.0, pal) {
            m.set_h(mh);
        }
        if lock_button(ui, m.liees, pal) && !ui.ctx().will_discard() {
            m.basculer_cadenas();
        }
        let mut mv = m.v;
        if field(ui, "Marge V (mm)", &mut mv, 0.0, 80.0, pal) {
            m.set_v(mv);
        }
    });

    // schéma coté : cotes en haut et à gauche, le reste pour le débit
    const FOOTER: f32 = 124.0;
    let (total_w, total_h) = (w + 2.0 * m.h, h + 2.0 * m.v);
    let schema_h = (height - (ui.cursor().top() - top) - FOOTER).max(240.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), schema_h), Sense::hover());
    let zone = Rect::from_min_max(rect.min + vec2(62.0, 40.0), rect.max - vec2(38.0, 22.0));
    let scale = (zone.width() / total_w as f32).min(zone.height() / total_h as f32).max(0.01);
    let stock = Rect::from_center_size(zone.center(), vec2(total_w as f32, total_h as f32) * scale);
    let part = Rect::from_center_size(zone.center(), vec2(w as f32, h as f32) * scale);
    let p = ui.painter_at(rect);

    p.rect_filled(stock, CornerRadius::ZERO, alpha(pal.ok.line, 0.32));
    if let Some((_, tex)) = &l.clamp_tex {
        let min = pos2(part.left() + l.clamp.origin.x as f32 * scale, 0.0);
        let bottom = part.bottom() - l.clamp.origin.y as f32 * scale;
        let size = vec2(l.clamp.nx as f32, l.clamp.ny as f32) * l.clamp.cell as f32 * scale;
        let r = Rect::from_min_size(pos2(min.x, bottom - size.y), size);
        p.with_clip_rect(stock.intersect(rect)).image(tex.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }
    p.rect_stroke(stock, CornerRadius::ZERO, Stroke::new(1.5, pal.text), StrokeKind::Outside);
    dashed(&p, part, Stroke::new(1.5, pal.accent));
    let zero = part.left_bottom();
    p.circle_filled(zero, 5.0, pal.window);
    p.circle_filled(zero, 4.0, pal.text);
    p.text(pos2(zero.x, stock.bottom() + 5.0), Align2::LEFT_TOP, "X0 Y0", regular(11.0), pal.weak2);

    let y = stock.top() - 24.0;
    let (mh, mv) = (fr(m.h), fr(m.v));
    dimension(&p, pos2(stock.left(), y), pos2(part.left(), y), &mh, pal.icon, -1.0, pal);
    dimension(&p, pos2(part.left(), y), pos2(part.right(), y), &fr(w), pal.accent_text, 0.0, pal);
    dimension(&p, pos2(part.right(), y), pos2(stock.right(), y), &mh, pal.icon, 1.0, pal);
    let x = stock.left() - 30.0;
    dimension(&p, pos2(x, stock.top()), pos2(x, part.top()), &mv, pal.icon, -1.0, pal);
    dimension(&p, pos2(x, part.top()), pos2(x, part.bottom()), &fr(h), pal.accent_text, 0.0, pal);
    dimension(&p, pos2(x, part.bottom()), pos2(x, stock.bottom()), &mv, pal.icon, 1.0, pal);

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(18.0, 4.0);
        legend(ui, "Libre : on peut brider", pal, |p, r| {
            p.rect_filled(r, CornerRadius::same(2), mix(pal.card, pal.ok.line, 0.45));
        });
        legend(ui, "Usinage / passage : interdit", pal, |p, r| {
            p.rect_filled(r, CornerRadius::same(2), pal.bad.line);
        });
        legend(ui, "Débit programmé (centré)", pal, |p, r| {
            p.extend(Shape::dashed_line(&[r.left_center(), r.right_center()], Stroke::new(1.5, pal.accent), 4.0, 2.0));
        });
    });
    ui.spacing_mut().item_spacing.y = 4.0;
    let size = format!("{} × {} mm", fr(total_w), fr(total_h));
    let project = format!(" · débit programmé {} × {} × {} mm, centré.", fr(w), fr(h), fr(t));
    sentence(ui, &[("Débit à préparer : ", false), (&size, true), (&project, false)], pal);
    let start = format!("X {mh} mm, Y {mv} mm");
    sentence(ui, &[("Point de départ (X0 Y0) : ", false), (&start, true), (" du coin avant gauche du débit.", false)], pal);
    let out = overflow(l, m);
    if out > 0.0 {
        let text = format!(
            "L'outil passe jusqu'à {} mm hors de ce débit : laisser cette bande libre ou augmenter les marges.",
            fr((out * 10.0).ceil() / 10.0)
        );
        check_line(ui, pal, &Check { level: Level::Info, text });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_comma_and_dot() {
        assert_eq!(parse_mm(" 12,5 "), Some(12.5));
        assert_eq!(parse_mm("12.5"), Some(12.5));
        assert_eq!(parse_mm("abc"), None);
    }
}
