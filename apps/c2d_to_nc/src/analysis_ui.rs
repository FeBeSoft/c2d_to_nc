//! Panneau du fichier sélectionné dans « Sortie » : son analyse (relue dans le G-code produit) ou
//! le texte du .nc tel qu'il sera exporté, en lecture seule.

use eframe::egui::{self, Align2, Color32, CornerRadius, Rect, RichText, ScrollArea, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use makercraft_cam::analysis::{FileReport, OpReport, fr};
use makercraft_cam::ext::{Check, Level, NcFile};
use makercraft_cam::job::tool_label;

use crate::summary::{fmt_minutes, plural};
use crate::theme::Palette;
use crate::widgets::{self, PillStyle, alpha, bold, mix, mono, regular};
use crate::{Action, Loaded, check_line};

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

pub fn file_panel(ui: &mut Ui, l: &Loaded, f: &NcFile, analysis: bool, pal: &Palette, actions: &mut Vec<Action>) {
    ui.add(egui::Label::new(RichText::new(&f.name).font(mono(14.0)).strong().color(pal.text)).wrap());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 14.0;
        let t = widgets::toggle(ui, analysis, "Analyse", pal);
        if t.clicked() {
            actions.push(Action::ToggleAnalysis);
        }
        t.on_hover_text("Coché : analyse du fichier. Décoché : le .nc qui sera exporté");
        let hint = if analysis { "décocher pour voir le .nc" } else { "vue du .nc (lecture seule)" };
        ui.label(RichText::new(hint).size(12.0).color(pal.weak));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let (label, font) = ("Zones de bridage", regular(12.5));
            let bw = widgets::text_width(ui.painter(), label, &font) + 24.0;
            let (r, _) = ui.allocate_exact_size(vec2(bw, 32.0), Sense::hover());
            if widgets::neutral_button(ui, r, label, font, pal).clicked() {
                actions.push(Action::Deselect);
            }
        });
    });
    if analysis {
        let height = ui.available_height();
        ScrollArea::vertical().id_salt(("analyse", &f.name)).auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            file_tab(ui, l, f, pal, height);
        });
    } else {
        nc_view(ui, f, pal);
    }
}

/// Texte du .nc, numéroté ; seules les lignes visibles sont dessinées.
fn nc_view(ui: &mut Ui, f: &NcFile, pal: &Palette) {
    const ROW: f32 = 19.0;
    const NUM: f32 = 58.0;
    let n = f.text.lines().count();
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 18.0), Sense::hover());
    let p = ui.painter();
    p.text(r.left_center(), Align2::LEFT_CENTER, "Lecture seule : c'est le fichier qui sera exporté", regular(12.0), pal.weak);
    p.text(r.right_center(), Align2::RIGHT_CENTER, format!("{} lignes", thousands(n as f64)), regular(12.0), pal.weak);
    let font = mono(12.5);
    egui::Frame::new().fill(pal.bar).stroke(Stroke::new(1.0, pal.bar_line)).corner_radius(CornerRadius::same(10)).inner_margin(8).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
        ScrollArea::both().id_salt(("nc", &f.name)).auto_shrink([false, false]).show_rows(ui, ROW, n, |ui, rows| {
            for (i, line) in f.text.lines().enumerate().skip(rows.start).take(rows.len()) {
                let w = NUM + widgets::text_width(ui.painter(), line, &font) + 8.0;
                let (r, _) = ui.allocate_exact_size(vec2(w.max(ui.available_width()), ROW), Sense::hover());
                let color = if line.starts_with('(') {
                    pal.weak
                } else if line.starts_with('M') || line.starts_with("G4 ") {
                    pal.accent_text
                } else {
                    pal.text
                };
                let p = ui.painter();
                p.text(pos2(r.left() + NUM - 14.0, r.center().y), Align2::RIGHT_CENTER, i + 1, font.clone(), alpha(pal.weak, 0.7));
                p.text(pos2(r.left() + NUM, r.center().y), Align2::LEFT_CENTER, line, font.clone(), color);
            }
        });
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

fn file_tab(ui: &mut Ui, l: &Loaded, f: &NcFile, pal: &Palette, height: f32) {
    let top = ui.cursor().top();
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
    // le schéma prend la place qui reste
    let rest = height - (ui.cursor().top() - top) - 34.0;
    plan_view(ui, l, r, pal, rest.clamp(240.0, 520.0));
}

/// Vue de dessus d'un fichier : brut, usinages, rapides, X0 Y0.
fn plan_view(ui: &mut Ui, l: &Loaded, r: &FileReport, pal: &Palette, max_h: f32) {
    let (w, h, _) = l.job.stock_size;
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let avail = ui.available_width();
    let scale = (avail / w as f32).min(max_h / h as f32);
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
