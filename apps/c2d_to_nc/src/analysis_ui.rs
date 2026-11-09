//! Carte « Analyse avant export » : un onglet par fichier .nc (relu dans le G-code produit) et un
//! onglet « Zones de bridage » (dessus XY, face XZ, côté YZ).

use eframe::egui::{self, Align2, Color32, CornerRadius, Pos2, Rect, Response, RichText, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use makercraft_cam::analysis::{FileReport, OpReport, fr};
use makercraft_cam::clamp::{self, ClampMap, spot_text};
use makercraft_cam::ext::{Check, Level, NcFile};
use makercraft_cam::job::tool_label;

use crate::summary::{fmt_minutes, plural};
use crate::theme::Palette;
use crate::widgets::{self, PillStyle, alpha, bold, mix, regular};
use crate::{Action, Loaded, card, check_line};

/// Texte court d'un fichier : outils et parcours (info-bulles).
pub fn file_detail(f: &NcFile) -> String {
    let tools: Vec<String> = f.report.tools.iter().map(tool_label).collect();
    let ops: Vec<String> = f.report.ops.iter().map(|o| format!("{} : {}", o.kind, o.name)).collect();
    let mut s = format!("{}\n{}", tools.join(" puis "), ops.join(" + "));
    if f.report.pauses > 0 {
        s.push_str("\nPause M0 à chaque changement d'outil");
    }
    if f.report.same_tool {
        s.push_str("\nMême outil que le fichier précédent : ne pas refaire le zéro");
    }
    s
}

/// Coupe la fin d'un texte trop long (« 2 · T102 · Drilling Too… »).
fn elide_end(s: &str, max: f32, measure: impl Fn(&str) -> f32) -> String {
    if measure(s) <= max {
        return s.to_owned();
    }
    let chars: Vec<char> = s.chars().collect();
    let mut n = chars.len();
    while n > 1 {
        n -= 1;
        let t: String = chars[..n].iter().collect::<String>() + "…";
        if measure(&t) <= max {
            return t;
        }
    }
    "…".to_owned()
}

/// Onglet cliquable.
fn tab(ui: &mut Ui, label: &str, selected: bool, pal: &Palette) -> Response {
    let font = if selected { bold(13.0) } else { regular(13.0) };
    let shown = elide_end(label, 230.0, |s| widgets::text_width(ui.painter(), s, &font));
    let tw = widgets::text_width(ui.painter(), &shown, &font);
    let (rect, _) = ui.allocate_exact_size(vec2(tw + 26.0, 32.0), Sense::hover());
    let resp = widgets::hit(ui, rect, label, true);
    let p = ui.painter();
    let (bg, line, fg) = if selected {
        (pal.accent_pill_bg, pal.accent, pal.accent_text)
    } else if resp.hovered() {
        (mix(pal.pill, pal.accent, 0.08), pal.pill_line, pal.text)
    } else {
        (pal.pill, pal.pill_line, pal.weak2)
    };
    p.rect_filled(rect, CornerRadius::same(8), bg);
    p.rect_stroke(rect, CornerRadius::same(8), Stroke::new(if selected { 1.5 } else { 1.0 }, line), StrokeKind::Inside);
    p.text(rect.center(), Align2::CENTER_CENTER, &shown, font, fg);
    if shown != label { resp.on_hover_text(label) } else { resp }
}

fn tab_label(i: usize, f: &NcFile) -> String {
    let tools: Vec<String> = f.report.tools.iter().map(|t| format!("T{}", t.number)).collect();
    if f.part.is_none() && f.report.ops.len() > 1 {
        return format!("{} · {} · fichier unique", i + 1, tools.join("+"));
    }
    let ops: Vec<&str> = f.report.ops.iter().map(|o| o.name.as_str()).collect();
    format!("{} · {} · {}", i + 1, tools.join("+"), ops.join(" + "))
}

pub fn analysis_card(ui: &mut Ui, l: &Loaded, pal: &Palette, actions: &mut Vec<Action>) {
    if l.files.is_empty() {
        return;
    }
    card(ui, pal, |ui| {
        ui.spacing_mut().item_spacing.y = 10.0;
        let w = ui.available_width();
        let (hr, _) = ui.allocate_exact_size(vec2(w, 24.0), Sense::hover());
        let p = ui.painter();
        p.text(pos2(hr.left(), hr.center().y), Align2::LEFT_CENTER, "Analyse avant export", bold(17.0), pal.text);
        p.text(pos2(hr.right(), hr.center().y), Align2::RIGHT_CENTER, "relue dans le G-code produit", regular(12.5), pal.weak2);

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for (i, f) in l.files.iter().enumerate() {
                if tab(ui, &tab_label(i, f), l.tab == i, pal).clicked() {
                    actions.push(Action::Tab(i));
                }
            }
            if tab(ui, "Zones de bridage", l.tab >= l.files.len(), pal).clicked() {
                actions.push(Action::Tab(l.files.len()));
            }
        });
        ui.add_space(2.0);
        match l.files.get(l.tab) {
            Some(f) => file_tab(ui, l, f, pal),
            None => clamp_tab(ui, l, pal),
        }
    });
}

fn kv(ui: &mut Ui, pal: &Palette, key: &str, value: String) {
    ui.label(RichText::new(key).size(13.0).color(pal.weak));
    ui.add(egui::Label::new(RichText::new(value).size(13.0).color(pal.text)).wrap());
    ui.end_row();
}

/// 10000 → « 10 000 ».
fn thousands(v: f64) -> String {
    let n = v.round().max(0.0) as u64;
    let s = n.to_string();
    let mut out = String::new();
    for (k, c) in s.chars().enumerate() {
        if k > 0 && (s.len() - k).is_multiple_of(3) {
            out.push('\u{202f}');
        }
        out.push(c);
    }
    out
}

fn list(v: &[f64]) -> String {
    if v.is_empty() { "-".to_owned() } else { v.iter().map(|x| fr(*x)).collect::<Vec<_>>().join(" / ") }
}

/// « Perçage · Drilling Toolpath 1 : 28 trous, 2 passes 1,59 / 3,1 mm, 1,9 m usinés ».
fn op_line(o: &OpReport) -> String {
    let k = o.kind.to_lowercase();
    let count = if k.starts_with("perçage") {
        plural(o.holes, "trou", "trous")
    } else if k.starts_with("découpe") {
        plural(o.entries, "contour", "contours")
    } else if k.starts_with("poche") {
        plural(o.entries, "zone", "zones")
    } else {
        plural(o.entries, "tracé", "tracés")
    };
    let passes = match o.levels.len() {
        0 => String::new(),
        1 => format!(", 1 passe à {} mm", fr(o.levels.first().copied().unwrap_or(0.0))),
        n => format!(", {n} passes {} mm", list(&o.levels)),
    };
    format!("{} · {} : {count}{passes}, {} m usinés", o.kind, o.name, fr(o.cut_length / 1000.0))
}

fn file_tab(ui: &mut Ui, l: &Loaded, f: &NcFile, pal: &Palette) {
    let r: &FileReport = &f.report;
    let (_, _, t) = l.job.stock_size;
    // outil et consigne
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
        let plain = PillStyle { bg: pal.pill, line: pal.pill_line, fg: pal.text, icon: pal.icon, bold: true };
        for tool in &r.tools {
            widgets::pill(ui, &tool_label(tool), plain, |p, rc, c| crate::icons::small(p, rc, crate::icons::Small::Machine, c));
        }
        let dot = |p: &egui::Painter, rc: Rect, c: Color32| {
            p.circle_filled(rc.center(), 4.0, c);
        };
        let (text, sc) = if r.same_tool {
            ("Même outil : ne rien démonter, ne pas refaire le zéro", pal.ok)
        } else if r.pauses > 0 {
            ("Pause M0 à chaque changement d'outil : refaire le zéro Z", pal.warn)
        } else {
            ("Monter cet outil et faire le zéro X Y Z", pal.warn)
        };
        widgets::pill(ui, text, PillStyle { bg: sc.bg, line: sc.line, fg: pal.text, icon: sc.line, bold: false }, dot);
    });

    // chiffres clés
    egui::Grid::new(("analyse", f.name.as_str())).num_columns(2).spacing([18.0, 6.0]).show(ui, |ui| {
        let zone = if r.swept.is_empty() {
            "aucune".to_owned()
        } else {
            format!(
                "X {} → {} · Y {} → {} mm (diamètre de l'outil compris)",
                fr(r.swept.min.x),
                fr(r.swept.max.x),
                fr(r.swept.min.y),
                fr(r.swept.max.y)
            )
        };
        kv(ui, pal, "Zone usinée", zone);
        kv(ui, pal, "Profondeur max", format!("{} mm (brut de {} mm)", fr(-r.z_min), fr(t)));
        let rpm = if r.rpm.is_empty() {
            "non réglée (pas de M3)".to_owned()
        } else {
            r.rpm.iter().map(|v| thousands(*v)).collect::<Vec<_>>().join(" / ") + " tr/min"
        };
        kv(ui, pal, "Broche", rpm);
        kv(ui, pal, "Avances", format!("coupe {} · plongée {} mm/min", list(&r.cut_feeds), list(&r.plunge_feeds)));
        kv(ui, pal, "Hauteur de sécurité", format!("Z {} mm", fr(r.safe_z)));
        kv(ui, pal, "Longueurs", format!("usinage {} m · rapides {} m", fr(r.cut_length / 1000.0), fr(r.rapid_length / 1000.0)));
        kv(ui, pal, "Durée estimée", format!("{} (sans les accélérations)", fmt_minutes(r.seconds)));
    });

    // parcours
    ui.label(RichText::new("Parcours").font(bold(14.0)).color(pal.text));
    ui.spacing_mut().item_spacing.y = 4.0;
    for o in &r.ops {
        ui.add(egui::Label::new(RichText::new(op_line(o)).size(13.0).color(pal.text)).wrap());
    }

    // alertes
    ui.add_space(6.0);
    ui.label(RichText::new("Alertes").font(bold(14.0)).color(pal.text));
    if r.alerts.is_empty() {
        check_line(ui, pal, &Check { level: Level::Ok, text: "Aucune alerte pour ce fichier".to_owned() });
    }
    for c in &r.alerts {
        check_line(ui, pal, c);
    }

    // vue de dessus
    ui.add_space(8.0);
    plan_view(ui, l, r, pal);
}

/// Vue de dessus d'un fichier : brut, usinages, rapides, X0 Y0.
fn plan_view(ui: &mut Ui, l: &Loaded, r: &FileReport, pal: &Palette) {
    let (w, h, _) = l.job.stock_size;
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let avail = ui.available_width();
    let scale = (avail / w as f32).min(260.0 / h as f32);
    let size = vec2(w as f32 * scale, h as f32 * scale);
    let (rect, _) = ui.allocate_exact_size(vec2(avail, size.y + 22.0), Sense::hover());
    let stock = Rect::from_min_size(pos2(rect.left() + (avail - size.x) / 2.0, rect.top() + 4.0), size);
    let p = ui.painter_at(rect.expand(6.0));
    let to = |x: f64, y: f64| pos2(stock.left() + x as f32 * scale, stock.bottom() - y as f32 * scale);
    p.rect_filled(stock, CornerRadius::same(2), mix(pal.pill, pal.warn.line, 0.10));
    p.rect_stroke(stock, CornerRadius::same(2), Stroke::new(1.0, pal.pill_line), StrokeKind::Inside);
    let rapid = Stroke::new(0.8, alpha(pal.weak, 0.7));
    let cut = Stroke::new(1.4, pal.accent);
    for s in &r.segs {
        let (a, b) = (to(s.a.x, s.a.y), to(s.b.x, s.b.y));
        if a.distance(b) < 0.3 {
            if !s.rapid && s.b.z < 0.0 && s.a.z >= 0.0 {
                p.circle_filled(b, 2.0, pal.accent);
            }
            continue;
        }
        if s.rapid {
            p.extend(Shape::dashed_line(&[a, b], rapid, 4.0, 3.0));
        } else if s.a.z < 0.0 || s.b.z < 0.0 {
            p.line_segment([a, b], cut);
        }
    }
    let o = to(0.0, 0.0);
    p.circle_filled(o, 4.0, pal.text);
    p.text(pos2(o.x + 6.0, o.y + 4.0), Align2::LEFT_TOP, "X0 Y0", regular(11.0), pal.weak2);
    p.text(pos2(stock.right(), stock.bottom() + 4.0), Align2::RIGHT_TOP, "trait plein : usinage · pointillés : rapides", regular(11.0), pal.weak2);
}

fn dashed_rect(p: &egui::Painter, r: Rect, stroke: Stroke) {
    let pts = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
    p.extend(Shape::dashed_line(&pts, stroke, 5.0, 3.0));
}

/// Onglet « Zones de bridage » : dessus (XY), face (XZ) et côté (YZ).
fn clamp_tab(ui: &mut Ui, l: &Loaded, pal: &Palette) {
    let m: &ClampMap = &l.clamp;
    let (w, h, t) = m.stock;
    ui.add(
        egui::Label::new(
            RichText::new(format!(
                "Calculé sur tout le travail (tous les fichiers) : rayon de chaque outil et marge de {} mm autour des usinages.",
                fr(clamp::MARGIN)
            ))
            .size(12.5)
            .color(pal.weak2),
        )
        .wrap(),
    );

    // mise en page des trois vues
    const SIDE: f32 = 84.0;
    const GAP: f32 = 12.0;
    const LABEL: f32 = 16.0;
    let dom_w = (m.nx as f64 * m.cell) as f32;
    let dom_h = (m.ny as f64 * m.cell) as f32;
    let avail = ui.available_width();
    let scale = ((avail - SIDE - GAP) / dom_w).min(330.0 / dom_h).max(0.1);
    let plan_size = vec2(dom_w * scale, dom_h * scale);
    let total = vec2(avail, LABEL + plan_size.y + GAP + SIDE + LABEL);
    let (rect, _) = ui.allocate_exact_size(total, Sense::hover());
    let p = ui.painter_at(rect);
    let plan = Rect::from_min_size(pos2(rect.left(), rect.top() + LABEL), plan_size);
    let front = Rect::from_min_size(pos2(plan.left(), plan.bottom() + GAP), vec2(plan_size.x, SIDE));
    let side = Rect::from_min_size(pos2(plan.right() + GAP, plan.top()), vec2(SIDE, plan_size.y));
    let to = |x: f64, y: f64| pos2(plan.left() + (x - m.origin.x) as f32 * scale, plan.bottom() - (y - m.origin.y) as f32 * scale);

    // dessus
    p.text(plan.left_top() - vec2(0.0, 2.0), Align2::LEFT_BOTTOM, "Dessus (XY)", bold(12.0), pal.weak2);
    p.rect_filled(plan, CornerRadius::ZERO, pal.card);
    if let Some((_, tex)) = &l.clamp_tex {
        p.image(tex.id(), plan, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }
    let stock = Rect::from_two_pos(to(0.0, 0.0), to(w, h));
    p.rect_stroke(stock, CornerRadius::ZERO, Stroke::new(1.5, pal.text), StrokeKind::Outside);
    for (k, sp) in m.spots.iter().enumerate() {
        let r = Rect::from_two_pos(to(sp.min.x, sp.min.y), to(sp.max.x, sp.max.y)).shrink(1.0);
        let stroke = Stroke::new(2.0, pal.accent);
        if sp.low_only {
            dashed_rect(&p, r, stroke);
        } else {
            p.rect_stroke(r, CornerRadius::same(2), stroke, StrokeKind::Inside);
        }
        let c = r.center();
        p.circle_filled(c, 9.0, pal.accent);
        p.text(c, Align2::CENTER_CENTER, (k + 1).to_string(), bold(12.0), pal.on_accent);
    }
    let o = to(0.0, 0.0);
    p.circle_filled(o, 4.0, pal.text);
    p.text(pos2(o.x + 6.0, o.y - 4.0), Align2::LEFT_BOTTOM, "X0 Y0", regular(11.0), pal.text);

    // hauteurs (face et côté)
    let z_top = m.safe_z + 2.0;
    let z_bot = -(t.max(m.max_depth()) + 1.0);
    let zs = SIDE / (z_top - z_bot) as f32;
    let fy = |z: f64| front.top() + (z_top - z) as f32 * zs;
    let sx = |z: f64| side.left() + (z - z_bot) as f32 * zs;
    let stock_fill = mix(pal.pill, pal.warn.line, 0.18);
    let cut_fill = alpha(pal.bad.line, 0.85);
    p.rect_filled(front, CornerRadius::ZERO, pal.card);
    p.rect_filled(side, CornerRadius::ZERO, pal.card);
    p.rect_filled(Rect::from_min_max(pos2(to(0.0, 0.0).x, fy(0.0)), pos2(to(w, 0.0).x, fy(-t))), CornerRadius::ZERO, stock_fill);
    p.rect_filled(Rect::from_min_max(pos2(sx(-t), to(0.0, h).y), pos2(sx(0.0), to(0.0, 0.0).y)), CornerRadius::ZERO, stock_fill);
    let cw = (m.cell as f32 * scale).max(1.0);
    for (i, d) in m.depth_x.iter().enumerate() {
        if *d > 0.0 {
            let x = plan.left() + i as f32 * cw;
            p.rect_filled(Rect::from_min_max(pos2(x, fy(0.0)), pos2(x + cw, fy(-d))), CornerRadius::ZERO, cut_fill);
        }
    }
    for (j, d) in m.depth_y.iter().enumerate() {
        if *d > 0.0 {
            let y = plan.bottom() - (j + 1) as f32 * cw;
            p.rect_filled(Rect::from_min_max(pos2(sx(-d), y), pos2(sx(0.0), y + cw)), CornerRadius::ZERO, cut_fill);
        }
    }
    let clamp_h = m.max_clamp_height();
    for (k, (z, color, label)) in
        [(m.safe_z, pal.weak2, format!("Z sécurité {}", fr(m.safe_z))), (clamp_h, pal.warn.line, format!("brides ≤ {} mm", fr(clamp_h)))]
            .into_iter()
            .enumerate()
    {
        let y = fy(z);
        p.extend(Shape::dashed_line(&[pos2(front.left(), y), pos2(front.right(), y)], Stroke::new(1.2, color), 6.0, 4.0));
        // Z de sécurité à gauche, brides à droite : les deux lignes sont proches
        let (tx, align) = if k == 0 { (front.left() + 4.0, Align2::LEFT_BOTTOM) } else { (front.right() - 4.0, Align2::RIGHT_BOTTOM) };
        p.text(pos2(tx, y - 1.0), align, label, regular(11.0), color);
        let x = sx(z);
        p.extend(Shape::dashed_line(&[pos2(x, side.top()), pos2(x, side.bottom())], Stroke::new(1.2, color), 6.0, 4.0));
    }
    p.line_segment([pos2(front.left(), fy(0.0)), pos2(front.right(), fy(0.0))], Stroke::new(0.6, alpha(pal.text, 0.4)));
    p.line_segment([pos2(sx(0.0), side.top()), pos2(sx(0.0), side.bottom())], Stroke::new(0.6, alpha(pal.text, 0.4)));
    p.rect_stroke(front, CornerRadius::ZERO, Stroke::new(1.0, pal.card_line), StrokeKind::Inside);
    p.rect_stroke(side, CornerRadius::ZERO, Stroke::new(1.0, pal.card_line), StrokeKind::Inside);
    p.text(front.left_bottom() + vec2(0.0, 2.0), Align2::LEFT_TOP, "Face (XZ)", bold(12.0), pal.weak2);
    p.text(side.left_bottom() + vec2(0.0, 2.0), Align2::LEFT_TOP, "Côté (YZ)", bold(12.0), pal.weak2);

    // légende
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(14.0, 6.0);
        for (c, text) in [
            (pal.ok.line, "Libre : l'outil ne passe jamais".to_owned()),
            (pal.warn.line, format!("Rapides à Z {} : bride basse", fr(m.safe_z))),
            (pal.bad.line, "Usinage + marge : interdit".to_owned()),
        ] {
            swatch(ui, c, &text, pal);
        }
    });
    ui.add(
        egui::Label::new(
            RichText::new(format!(
                "Brides : {} mm au maximum au-dessus du brut là où l'outil passe en rapide (Z de sécurité {} mm, marge {} mm).",
                fr(clamp_h),
                fr(m.safe_z),
                fr(clamp::CLEARANCE)
            ))
            .size(13.0)
            .color(pal.text),
        )
        .wrap(),
    );

    // emplacements
    ui.label(RichText::new("Emplacements proposés").font(bold(14.0)).color(pal.text));
    ui.spacing_mut().item_spacing.y = 4.0;
    if m.spots.is_empty() {
        check_line(
            ui,
            pal,
            &Check {
                level: Level::Warn,
                text: format!(
                    "Aucune zone libre d'au moins {} × {} mm sur le brut : brider sur la table autour du brut, ou ajouter des attaches",
                    fr(clamp::MIN_SPOT),
                    fr(clamp::MIN_SPOT)
                ),
            },
        );
    }
    for (k, sp) in m.spots.iter().enumerate() {
        let level = if sp.low_only {
            Level::Warn
        } else if sp.on_part {
            Level::Info
        } else {
            Level::Ok
        };
        check_line(ui, pal, &Check { level, text: spot_text(k, sp) });
    }
}

fn swatch(ui: &mut Ui, c: Color32, text: &str, pal: &Palette) {
    let font = regular(12.5);
    let tw = widgets::text_width(ui.painter(), text, &font);
    let (r, _) = ui.allocate_exact_size(vec2(14.0 + 6.0 + tw, 18.0), Sense::hover());
    let p = ui.painter();
    let sq = Rect::from_min_size(Pos2::new(r.left(), r.center().y - 6.0), vec2(14.0, 12.0));
    p.rect_filled(sq, CornerRadius::same(2), alpha(c, 0.65));
    p.text(pos2(sq.right() + 6.0, r.center().y), Align2::LEFT_CENTER, text, font, pal.text);
}
