//! Zones de bridage : où l'outil ne passe jamais (on peut y brider), où il ne fait que passer en
//! rapide à la hauteur de sécurité (brides basses seulement) et où il usine. Calculé sur tout le
//! travail (tous les fichiers), avec le rayon de chaque outil et une marge autour des usinages.

use std::fmt::Write as _;

use makercraft_geom::{Vec2, Vec3};

use crate::job::Job;

/// Marge autour des zones usinées (mm).
pub const MARGIN: f64 = 2.0;
/// Bande de table autour du brut prise en compte (mm).
pub const BORDER: f64 = 20.0;
/// Écart minimal entre le haut d'une bride et la pointe de l'outil en rapide (mm).
pub const CLEARANCE: f64 = 2.0;
/// Dimension minimale d'un emplacement proposé (mm).
pub const MIN_SPOT: f64 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Zone {
    /// l'outil ne passe jamais au-dessus
    Free,
    /// l'outil y passe en rapide à la hauteur de sécurité
    Overflight,
    /// l'outil y usine ou y descend (avec la marge)
    Machined,
}

/// Emplacement proposé pour une bride (rectangle en mm, coordonnées machine).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    pub min: Vec2,
    pub max: Vec2,
    /// survolé en rapide : bride basse seulement
    pub low_only: bool,
    /// sur une pièce découpée (la bride la tient jusqu'au bout) plutôt que sur la chute
    pub on_part: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClampMap {
    /// côté d'une cellule (mm)
    pub cell: f64,
    /// coin avant gauche du domaine (brut + bande de table)
    pub origin: Vec2,
    pub nx: usize,
    pub ny: usize,
    /// zones, ligne par ligne depuis l'avant (Y croissant)
    pub zones: Vec<Zone>,
    pub stock: (f64, f64, f64),
    pub safe_z: f64,
    /// profondeur maximale usinée par colonne X et par ligne Y (mm, positive ; 0 = rien)
    pub depth_x: Vec<f64>,
    pub depth_y: Vec<f64>,
    pub spots: Vec<Spot>,
}

fn dist_to_segment(p: Vec2, a: Vec2, b: Vec2) -> f64 {
    let ab = b - a;
    let l2 = ab.dot(ab);
    let t = if l2 < 1e-12 { 0.0 } else { ((p - a).dot(ab) / l2).clamp(0.0, 1.0) };
    (p - (a + ab * t)).length()
}

impl ClampMap {
    fn new(job: &Job) -> Self {
        let (w, h, t) = job.stock_size;
        let (w, h) = (w.max(1.0), h.max(1.0));
        let cell = ((w.max(h) + 2.0 * BORDER) / 360.0).max(0.25);
        let nx = ((w + 2.0 * BORDER) / cell).ceil().max(1.0) as usize;
        let ny = ((h + 2.0 * BORDER) / cell).ceil().max(1.0) as usize;
        Self {
            cell,
            origin: Vec2::new(-BORDER, -BORDER),
            nx,
            ny,
            zones: vec![Zone::Free; nx * ny],
            stock: (w, h, t),
            safe_z: job.heights.safe_z,
            depth_x: vec![0.0; nx],
            depth_y: vec![0.0; ny],
            spots: Vec::new(),
        }
    }

    pub fn zone(&self, i: usize, j: usize) -> Zone {
        self.zones.get(j * self.nx + i).copied().unwrap_or(Zone::Free)
    }

    pub fn center(&self, i: usize, j: usize) -> Vec2 {
        self.origin + Vec2::new((i as f64 + 0.5) * self.cell, (j as f64 + 0.5) * self.cell)
    }

    /// Hauteur maximale d'une bride au-dessus du brut là où l'outil passe en rapide.
    pub fn max_clamp_height(&self) -> f64 {
        (self.safe_z - CLEARANCE).max(0.0)
    }

    /// Profondeur maximale usinée (mm, positive).
    pub fn max_depth(&self) -> f64 {
        self.depth_x.iter().copied().fold(0.0, f64::max)
    }

    /// Emprise (coin min, coin max, en mm) de tout ce que l'outil usine ou survole.
    pub fn occupied(&self) -> Option<(Vec2, Vec2)> {
        let (mut lo, mut hi) = ((usize::MAX, usize::MAX), (0, 0));
        for (k, z) in self.zones.iter().enumerate() {
            if *z != Zone::Free {
                let (i, j) = (k % self.nx, k / self.nx);
                lo = (lo.0.min(i), lo.1.min(j));
                hi = (hi.0.max(i + 1), hi.1.max(j + 1));
            }
        }
        if hi == (0, 0) {
            return None;
        }
        let at = |(i, j): (usize, usize)| self.origin + Vec2::new(i as f64 * self.cell, j as f64 * self.cell);
        Some((at(lo), at(hi)))
    }

    fn index_range(&self, lo: f64, hi: f64, origin: f64, n: usize) -> Option<(usize, usize)> {
        let a = ((lo - origin) / self.cell).floor();
        let b = ((hi - origin) / self.cell).floor();
        if b < 0.0 || a >= n as f64 {
            return None;
        }
        Some((a.max(0.0) as usize, (b as usize).min(n - 1)))
    }

    /// Marque les cellules à moins de `rad` du segment ; `depth` (> 0) : profondeur usinée à
    /// moins de `depth_rad`.
    fn mark(&mut self, a: Vec2, b: Vec2, rad: f64, zone: Zone, depth: f64, depth_rad: f64) {
        let half = self.cell * 0.5;
        let r = rad + half;
        let Some((i0, i1)) = self.index_range(a.x.min(b.x) - r, a.x.max(b.x) + r, self.origin.x, self.nx) else { return };
        let Some((j0, j1)) = self.index_range(a.y.min(b.y) - r, a.y.max(b.y) + r, self.origin.y, self.ny) else { return };
        for j in j0..=j1 {
            for i in i0..=i1 {
                let d = dist_to_segment(self.center(i, j), a, b);
                if d <= r
                    && let Some(z) = self.zones.get_mut(j * self.nx + i)
                    && *z < zone
                {
                    *z = zone;
                }
                if depth > 0.0 && d <= depth_rad + half {
                    if let Some(v) = self.depth_x.get_mut(i) {
                        *v = v.max(depth);
                    }
                    if let Some(v) = self.depth_y.get_mut(j) {
                        *v = v.max(depth);
                    }
                }
            }
        }
    }

    /// Cellule (i, j) dans le brut ?
    fn in_stock(&self, i: usize, j: usize) -> bool {
        let c = self.center(i, j);
        c.x >= 0.0 && c.y >= 0.0 && c.x <= self.stock.0 && c.y <= self.stock.1
    }

    fn find_spots(&mut self) {
        let min_cells = (MIN_SPOT / self.cell).ceil().max(1.0) as usize;
        let mut taken = vec![false; self.nx * self.ny];
        let mut spots = Vec::new();
        for low_only in [false, true] {
            let limit = if low_only { 6 } else { 4 };
            while spots.len() < limit {
                let ok: Vec<bool> = (0..self.nx * self.ny)
                    .map(|k| {
                        let (i, j) = (k % self.nx, k / self.nx);
                        let z = self.zones.get(k).copied().unwrap_or(Zone::Machined);
                        let allowed = if low_only { z != Zone::Machined } else { z == Zone::Free };
                        allowed && !taken.get(k).copied().unwrap_or(true) && self.in_stock(i, j)
                    })
                    .collect();
                let Some((i0, j0, i1, j1)) = best_rect(&ok, self.nx, self.ny, min_cells) else { break };
                for j in j0..=j1 {
                    for i in i0..=i1 {
                        if let Some(t) = taken.get_mut(j * self.nx + i) {
                            *t = true;
                        }
                    }
                }
                let min = self.origin + Vec2::new(i0 as f64 * self.cell, j0 as f64 * self.cell);
                let max = self.origin + Vec2::new((i1 + 1) as f64 * self.cell, (j1 + 1) as f64 * self.cell);
                let clip = |p: Vec2| Vec2::new(p.x.clamp(0.0, self.stock.0), p.y.clamp(0.0, self.stock.1));
                let has_rapids = (j0..=j1).any(|j| (i0..=i1).any(|i| self.zone(i, j) == Zone::Overflight));
                spots.push(Spot { min: clip(min), max: clip(max), low_only: has_rapids, on_part: false });
            }
        }
        self.spots = spots;
    }
}

/// Plus grand rectangle de cellules `true` d'au moins `min` cellules de côté :
/// (i0, j0, i1, j1) inclusifs.
fn best_rect(ok: &[bool], nx: usize, ny: usize, min: usize) -> Option<(usize, usize, usize, usize)> {
    let mut hist = vec![0usize; nx];
    let mut best: Option<(usize, (usize, usize, usize, usize))> = None;
    for j in 0..ny {
        for (i, hv) in hist.iter_mut().enumerate() {
            *hv = if ok.get(j * nx + i).copied().unwrap_or(false) { *hv + 1 } else { 0 };
        }
        let mut stack: Vec<usize> = Vec::new();
        for i in 0..=nx {
            let cur = if i < nx { hist.get(i).copied().unwrap_or(0) } else { 0 };
            while let Some(&top) = stack.last() {
                let ht = hist.get(top).copied().unwrap_or(0);
                if ht <= cur {
                    break;
                }
                stack.pop();
                let left = stack.last().map_or(0, |&s| s + 1);
                let width = i - left;
                if width >= min && ht >= min {
                    let area = width * ht;
                    if best.is_none_or(|(a, _)| area > a) {
                        best = Some((area, (left, j + 1 - ht, i - 1, j)));
                    }
                }
            }
            stack.push(i);
        }
    }
    best.map(|(_, r)| r)
}

/// Calcule les zones de bridage de tout le travail.
pub fn clamp_map(job: &Job) -> ClampMap {
    let mut m = ClampMap::new(job);
    let safe = job.heights.safe_z;
    let mut pos = Vec3::new(0.0, 0.0, safe);
    let mut last_r = 0.0;
    for g in &job.groups {
        let r = g.tool.diameter / 2.0;
        last_r = r;
        for op in &g.ops {
            for mv in op.moves() {
                let b = mv.target();
                let low = pos.z.min(b.z);
                if low < safe - 1e-3 {
                    m.mark(pos.xy(), b.xy(), r + MARGIN, Zone::Machined, (-low).max(0.0), r);
                } else {
                    m.mark(pos.xy(), b.xy(), r, Zone::Overflight, 0.0, 0.0);
                }
                pos = b;
            }
        }
    }
    // retour en X0 Y0 à la hauteur de sécurité en fin de fichier
    m.mark(pos.xy(), Vec2::ZERO, last_r, Zone::Overflight, 0.0, 0.0);
    m.find_spots();
    for sp in &mut m.spots {
        let c = (sp.min + sp.max) * 0.5;
        sp.on_part = job.design.iter().any(|d| d.closed && d.contains(c));
    }
    // sur la chute d'abord (elle reste en place), puis sur les pièces
    m.spots.sort_by_key(|s| (s.low_only, s.on_part));
    m
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Schéma SVG (dessus XY, face XZ, côté YZ) des zones de bridage, à imprimer pour la machine.
pub fn svg(m: &ClampMap, title: &str) -> String {
    use crate::analysis::fr;
    const S: f64 = 3.0; // px par mm (plan)
    const ZS: f64 = 5.0; // px par mm (hauteurs)
    const PAD: f64 = 14.0;
    let (w, h, t) = m.stock;
    let dw = m.nx as f64 * m.cell;
    let dh = m.ny as f64 * m.cell;
    let z_top = m.safe_z + 2.0;
    let z_bot = -(t.max(m.max_depth()) + 1.0);
    let zh = (z_top - z_bot) * ZS;
    let plan_w = dw * S;
    let plan_h = dh * S;
    let width = PAD * 3.0 + plan_w + zh;
    let legend_h = 26.0 + 18.0 * (4 + m.spots.len()) as f64;
    let height = PAD * 3.0 + plan_h + zh + legend_h + 24.0;
    // repère : plan en haut à gauche, Y vers le haut
    let px = |p: Vec2| (PAD + (p.x - m.origin.x) * S, PAD + (dh - (p.y - m.origin.y)) * S);
    let front_y = |z: f64| PAD * 2.0 + plan_h + (z_top - z) * ZS; // vue de face sous le plan
    let side_x = |z: f64| PAD * 2.0 + plan_w + (z - z_bot) * ZS; // vue de côté à droite
    let mut s = String::new();
    let _ = writeln!(
        s,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width:.0}" height="{height:.0}" viewBox="0 0 {width:.0} {height:.0}" font-family="sans-serif" font-size="12">"#
    );
    let _ = writeln!(s, r##"<rect width="{width:.0}" height="{height:.0}" fill="#ffffff"/>"##);
    let colors = |z: Zone| match z {
        Zone::Free => "#bfe8c9",
        Zone::Overflight => "#fde3a7",
        Zone::Machined => "#f6b3b3",
    };
    // plan : bandes de cellules de même zone (bords nets, sans liseré entre les lignes)
    s.push_str("<g shape-rendering=\"crispEdges\">\n");
    for j in 0..m.ny {
        let mut i = 0;
        while i < m.nx {
            let z = m.zone(i, j);
            let start = i;
            while i < m.nx && m.zone(i, j) == z {
                i += 1;
            }
            let (x, y) = px(m.origin + Vec2::new(start as f64 * m.cell, (j + 1) as f64 * m.cell));
            let _ = writeln!(
                s,
                r#"<rect x="{x:.2}" y="{y:.2}" width="{:.2}" height="{:.2}" fill="{}"/>"#,
                (i - start) as f64 * m.cell * S,
                m.cell * S + 0.3,
                colors(z)
            );
        }
    }
    s.push_str("</g>\n");
    let (sx, sy) = px(Vec2::new(0.0, h));
    let _ = writeln!(
        s,
        r##"<rect x="{sx:.2}" y="{sy:.2}" width="{:.2}" height="{:.2}" fill="none" stroke="#5b4a2f" stroke-width="1.5"/>"##,
        w * S,
        h * S
    );
    let (ox, oy) = px(Vec2::ZERO);
    let _ = writeln!(s, r##"<circle cx="{ox:.1}" cy="{oy:.1}" r="4" fill="#1f2937"/><text x="{:.1}" y="{:.1}">X0 Y0</text>"##, ox + 6.0, oy - 6.0);
    for (k, sp) in m.spots.iter().enumerate() {
        let (x0, y0) = px(Vec2::new(sp.min.x, sp.max.y));
        let (x1, y1) = px(Vec2::new(sp.max.x, sp.min.y));
        let dash = if sp.low_only { r#" stroke-dasharray="5 3""# } else { "" };
        let _ = writeln!(
            s,
            r##"<rect x="{x0:.1}" y="{y0:.1}" width="{:.1}" height="{:.1}" fill="none" stroke="#1d4ed8" stroke-width="2"{dash}/><text x="{:.1}" y="{:.1}" font-weight="bold" fill="#1d4ed8" text-anchor="middle" dominant-baseline="middle">{}</text>"##,
            x1 - x0,
            y1 - y0,
            (x0 + x1) / 2.0,
            (y0 + y1) / 2.0,
            k + 1
        );
    }
    // vue de face (XZ) : brut, profondeurs, hauteur de sécurité, hauteur max des brides
    let (fx0, _) = px(Vec2::new(m.origin.x, 0.0));
    let (stock_x0, _) = px(Vec2::ZERO);
    let _ = writeln!(
        s,
        r##"<rect x="{stock_x0:.1}" y="{:.1}" width="{:.1}" height="{:.1}" fill="#f3e9d2" stroke="#8a7350"/>"##,
        front_y(0.0),
        w * S,
        t * ZS
    );
    for (i, d) in m.depth_x.iter().enumerate() {
        if *d > 0.0 {
            let x = fx0 + i as f64 * m.cell * S;
            let _ =
                writeln!(s, r##"<rect x="{x:.2}" y="{:.2}" width="{:.2}" height="{:.2}" fill="#e05252"/>"##, front_y(0.0), m.cell * S + 0.3, d * ZS);
        }
    }
    let (_, sy_top) = px(Vec2::new(0.0, h));
    let _ =
        writeln!(s, r##"<rect x="{:.1}" y="{sy_top:.1}" width="{:.1}" height="{:.1}" fill="#f3e9d2" stroke="#8a7350"/>"##, side_x(-t), t * ZS, h * S);
    for (j, d) in m.depth_y.iter().enumerate() {
        if *d > 0.0 {
            let (_, y) = px(m.origin + Vec2::new(0.0, (j + 1) as f64 * m.cell));
            let _ =
                writeln!(s, r##"<rect x="{:.2}" y="{y:.2}" width="{:.2}" height="{:.2}" fill="#e05252"/>"##, side_x(-d), d * ZS, m.cell * S + 0.3);
        }
    }
    let clamp = m.max_clamp_height();
    for (z, color, label, right) in
        [(m.safe_z, "#6b7280", format!("Z sécurité {}", fr(m.safe_z)), false), (clamp, "#b45309", format!("brides ≤ {} mm", fr(clamp)), true)]
    {
        let y = front_y(z);
        let (tx, anchor) = if right { (PAD + plan_w - 2.0, "end") } else { (PAD + 2.0, "start") };
        let _ = writeln!(
            s,
            r#"<line x1="{PAD}" y1="{y:.1}" x2="{:.1}" y2="{y:.1}" stroke="{color}" stroke-dasharray="6 4"/><text x="{tx:.1}" y="{:.1}" fill="{color}" text-anchor="{anchor}">{}</text>"#,
            PAD + plan_w,
            y - 3.0,
            esc(&label)
        );
        let x = side_x(z);
        let _ = writeln!(s, r#"<line x1="{x:.1}" y1="{PAD}" x2="{x:.1}" y2="{:.1}" stroke="{color}" stroke-dasharray="6 4"/>"#, PAD + plan_h);
    }
    let _ = writeln!(s, r#"<text x="{PAD}" y="{:.1}" font-weight="bold">Face (XZ)</text>"#, front_y(z_bot) + 14.0);
    let _ = writeln!(s, r#"<text x="{:.1}" y="{:.1}" font-weight="bold">Côté (YZ)</text>"#, side_x(z_bot), PAD + plan_h + 14.0);
    // légende
    // sous le titre « Face (XZ) »
    let mut y = PAD * 3.0 + plan_h + zh + 32.0;
    let _ = writeln!(
        s,
        r#"<text x="{PAD}" y="{y:.0}" font-weight="bold">{}</text>"#,
        esc(&format!("{title} - zones de bridage (dessus XY, face XZ, côté YZ)"))
    );
    for (c, label) in [
        ("#bfe8c9", "libre : l'outil ne passe jamais au-dessus".to_owned()),
        ("#fde3a7", format!("survolé en rapide à Z {} : bride basse seulement (≤ {} mm au-dessus du brut)", fr(m.safe_z), fr(clamp))),
        ("#f6b3b3", format!("usiné ou descente de l'outil, marge {} mm comprise : interdit", fr(MARGIN))),
    ] {
        y += 18.0;
        let _ = writeln!(
            s,
            r#"<rect x="{PAD}" y="{:.0}" width="14" height="10" fill="{c}"/><text x="{:.0}" y="{y:.0}">{}</text>"#,
            y - 10.0,
            PAD + 20.0,
            esc(&label)
        );
    }
    y += 18.0;
    let _ = writeln!(s, r#"<text x="{PAD}" y="{y:.0}">Emplacements proposés (cadres bleus, pointillés = bride basse) :</text>"#);
    for (k, sp) in m.spots.iter().enumerate() {
        y += 18.0;
        let _ = writeln!(s, r#"<text x="{:.0}" y="{y:.0}">{}</text>"#, PAD + 20.0, esc(&spot_text(k, sp)));
    }
    s.push_str("</svg>\n");
    s
}

/// « 1 : X 182,8 → 200, Y 0 → 150 (17,2 × 150 mm) ».
pub fn spot_text(k: usize, sp: &Spot) -> String {
    use crate::analysis::fr;
    let size = sp.max - sp.min;
    format!(
        "{} : X {} → {}, Y {} → {} ({} × {} mm){}",
        k + 1,
        fr(sp.min.x),
        fr(sp.max.x),
        fr(sp.min.y),
        fr(sp.max.y),
        fr(size.x),
        fr(size.y),
        match (sp.low_only, sp.on_part) {
            (false, false) => "",
            (true, false) => ", bride basse",
            (false, true) => ", sur une pièce (vis ou bride : elle la tient jusqu'au bout)",
            (true, true) => ", bride basse, sur une pièce",
        }
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::job::ToolGroup;
    use crate::{Heights, Move, Operation, Step};
    use makercraft_c2d::{Tool, ToolKind};

    fn job_with(steps: Vec<Step>) -> Job {
        let tool = Tool { number: 102, name: "Fraise".into(), kind: ToolKind::Flat, diameter: 4.0, angle: 0.0 };
        let op = Operation { name: "Contour".into(), kind: "Découpe".into(), rpm: 10000.0, steps, warnings: vec![] };
        Job {
            title: "essai".into(),
            stock_size: (100.0, 60.0, 3.0),
            machine: String::new(),
            heights: Heights { safe_z: 10.0, clear_z: 1.0 },
            groups: vec![ToolGroup { tool, ops: vec![op] }],
            design: vec![],
            warnings: vec![],
        }
    }

    #[test]
    fn largest_rectangle() {
        // 4 × 3, colonne 0 bloquée
        let ok = [false, true, true, true, false, true, true, true, false, true, true, false];
        // deux rectangles de 6 cellules : le premier trouvé (lignes 0-1) est gardé
        assert_eq!(best_rect(&ok, 4, 3, 1), Some((1, 0, 3, 1)));
        assert_eq!(best_rect(&ok, 4, 3, 3), None);
        assert_eq!(best_rect(&ok, 4, 3, 4), None);
    }

    #[test]
    fn machined_area_is_forbidden_and_edges_are_free() {
        let p = |x, y, z| Step::Move(Move::Rapid(Vec3::new(x, y, z)));
        let f = |x, y, z| Step::Move(Move::Feed(Vec3::new(x, y, z), 800.0));
        // carré 20..40 × 20..40 découpé à 3 mm
        let j = job_with(vec![
            p(20.0, 20.0, 10.0),
            p(20.0, 20.0, 1.0),
            f(20.0, 20.0, -3.0),
            f(40.0, 20.0, -3.0),
            f(40.0, 40.0, -3.0),
            f(20.0, 40.0, -3.0),
            f(20.0, 20.0, -3.0),
            p(20.0, 20.0, 10.0),
        ]);
        let m = clamp_map(&j);
        let at = |x: f64, y: f64| {
            let i = ((x - m.origin.x) / m.cell) as usize;
            let jj = ((y - m.origin.y) / m.cell) as usize;
            m.zone(i, jj)
        };
        assert_eq!(at(30.0, 20.0), Zone::Machined);
        assert_eq!(at(30.0, 16.5), Zone::Machined, "rayon 2 + marge 2");
        assert_eq!(at(30.0, 30.0), Zone::Free, "intérieur jamais survolé");
        assert_eq!(at(90.0, 50.0), Zone::Free);
        assert_eq!(at(10.0, 10.0), Zone::Overflight, "trajet rapide depuis X0 Y0");
        assert!((m.max_depth() - 3.0).abs() < 1e-9);
        assert!((m.max_clamp_height() - 8.0).abs() < 1e-9);
        // de X0 Y0 (rayon 2) au bord droit du carré (40 + rayon 2 + marge 2)
        let Some((lo, hi)) = m.occupied() else { panic!("emprise vide") };
        assert!((lo.x + 2.0).abs() < 2.0 * m.cell && (lo.y + 2.0).abs() < 2.0 * m.cell, "{lo:?}");
        assert!((hi.x - 44.0).abs() < 2.0 * m.cell && (hi.y - 44.0).abs() < 2.0 * m.cell, "{hi:?}");
        let first = m.spots.first().copied();
        assert!(first.is_some_and(|s| !s.low_only && s.min.x >= 44.0 && (s.max.x - 100.0).abs() < 1e-9), "{:?}", m.spots);
        let svg = svg(&m, "essai");
        assert!(svg.starts_with("<svg") && svg.contains("zones de bridage"));
    }
}
