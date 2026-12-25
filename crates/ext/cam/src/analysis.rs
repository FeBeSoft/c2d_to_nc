//! Analyse d'un fichier G-code produit, relu ligne par ligne : ce qui est affiché correspond
//! exactement à ce que la machine recevra (zone usinée, profondeurs, avances, durée, alertes).

use makercraft_c2d::Tool;
use makercraft_geom::{Bounds2, Vec2, Vec3};

use crate::ext::{Check, Level};
use crate::{Operation, RAPID_RATE};

const EPS: f64 = 1e-6;

/// Un segment parcouru (pour le dessin) ; `tool` : indice de l'outil dans le fichier.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Seg {
    pub a: Vec3,
    pub b: Vec3,
    pub rapid: bool,
    pub tool: usize,
}

/// Bilan d'un parcours du fichier.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct OpReport {
    /// Découpe, Poche, Perçage, Gravure…
    pub kind: String,
    pub name: String,
    /// entrées dans la matière en usinage (une par contour, trou ou zone)
    pub entries: usize,
    /// dont entrées en plongée verticale (sans rampe)
    pub vertical_entries: usize,
    /// positions XY percées (perçage)
    pub holes: usize,
    /// profondeurs des passes (mm, positives), de la moins à la plus profonde
    pub levels: Vec<f64>,
    /// profondeur maximale (mm, positive)
    pub depth: f64,
    pub cut_length: f64,
}

/// Bilan d'un fichier .nc.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FileReport {
    /// outils, dans l'ordre (plusieurs dans le fichier unique)
    pub tools: Vec<Tool>,
    /// même outil que le fichier précédent : ne pas refaire le zéro
    pub same_tool: bool,
    pub rpm: Vec<f64>,
    /// avances de coupe (mm/min)
    pub cut_feeds: Vec<f64>,
    /// avances de plongée (mm/min)
    pub plunge_feeds: Vec<f64>,
    /// Z le plus bas atteint (≤ 0)
    pub z_min: f64,
    /// Z des déplacements rapides (hauteur de sécurité)
    pub safe_z: f64,
    /// zone balayée par l'outil dans la matière (axe ± rayon)
    pub swept: Bounds2,
    pub cut_length: f64,
    pub rapid_length: f64,
    pub seconds: f64,
    /// pauses M0 (changements d'outil du fichier unique)
    pub pauses: usize,
    pub ops: Vec<OpReport>,
    pub alerts: Vec<Check>,
    pub segs: Vec<Seg>,
}

fn push_unique(v: &mut Vec<f64>, x: f64) {
    if !v.iter().any(|o| (o - x).abs() < 1e-3) {
        v.push(x);
    }
}

/// Nombre à la française : 1.5875 → « 1,59 », 3.0 → « 3 ».
pub fn fr(v: f64) -> String {
    let s = format!("{v:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-0" { "0".to_owned() } else { s.replace('.', ",") }
}

/// Sépare le code de son commentaire « ( … ) ».
fn split_comment(line: &str) -> (&str, Option<&str>) {
    match line.find('(') {
        Some(i) => {
            let rest = &line[i + 1..];
            let c = rest.find(')').map_or(rest, |j| &rest[..j]);
            (&line[..i], Some(c.trim()))
        }
        None => (line, None),
    }
}

/// Mots G-code d'une ligne : (lettre majuscule, valeur).
fn words(code: &str) -> Vec<(char, f64)> {
    let mut out = Vec::new();
    let cs: Vec<char> = code.chars().collect();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i].to_ascii_uppercase();
        if c.is_ascii_alphabetic() {
            let start = i + 1;
            let mut j = start;
            while j < cs.len() && (cs[j].is_ascii_digit() || cs[j] == '.' || cs[j] == '-' || cs[j] == '+') {
                j += 1;
            }
            let s: String = cs[start..j].iter().collect();
            if let Ok(v) = s.parse::<f64>() {
                out.push((c, v));
            }
            i = j.max(i + 1);
        } else {
            i += 1;
        }
    }
    out
}

struct OpAcc {
    rep: OpReport,
    holes: Vec<Vec2>,
    levels_xy: Vec<f64>,
    levels_z: Vec<f64>,
}

impl OpAcc {
    fn new(op: Option<&&Operation>, fallback: &str) -> Self {
        let (kind, name) = match op {
            Some(o) => (o.kind.clone(), o.name.clone()),
            None => match fallback.split_once(" : ") {
                Some((k, n)) => (k.to_owned(), n.to_owned()),
                None => (String::new(), fallback.to_owned()),
            },
        };
        Self { rep: OpReport { kind, name, ..OpReport::default() }, holes: Vec::new(), levels_xy: Vec::new(), levels_z: Vec::new() }
    }

    fn finish(mut self) -> OpReport {
        self.rep.holes = self.holes.len();
        let mut lv = if self.levels_xy.is_empty() { self.levels_z } else { self.levels_xy };
        lv.sort_by(f64::total_cmp);
        self.rep.levels = lv;
        self.rep
    }
}

/// Analyse le texte G-code d'un fichier. `tools` : outils dans l'ordre du fichier (le suivant
/// après chaque M0) ; `ops` : parcours dans l'ordre (pour leurs noms et remarques) ;
/// `stock` : brut (largeur, profondeur, épaisseur).
pub fn analyze(text: &str, tools: &[Tool], ops: &[&Operation], stock: (f64, f64, f64)) -> FileReport {
    let mut r = FileReport { tools: tools.to_vec(), ..FileReport::default() };
    let first_z = text.lines().filter_map(|l| split_comment(l).0.split_whitespace().find_map(|w| w.strip_prefix('Z'))).find_map(|z| z.parse().ok());
    let mut pos = Vec3::new(0.0, 0.0, first_z.unwrap_or(0.0));
    let mut motion = 0u8;
    let mut feed = 0.0f64;
    let mut tool = 0usize;
    let mut acc: Option<OpAcc> = None;
    let mut done: Vec<OpReport> = Vec::new();

    for raw in text.lines() {
        let (code, comment) = split_comment(raw);
        if let Some(c) = comment {
            // un titre long continue sur la ligne suivante : sa fin peut manquer ici
            if let Some(rest) = c.strip_prefix("--- ").map(|s| s.strip_suffix(" ---").unwrap_or(s)) {
                if let Some(a) = acc.take() {
                    done.push(a.finish());
                }
                acc = Some(OpAcc::new(ops.get(done.len()), rest));
            } else if c.starts_with("Meme outil") {
                r.same_tool = true;
            }
        }
        let mut target = pos;
        let mut moved = false;
        for (letter, v) in words(code) {
            match letter {
                'G' if v == 0.0 => motion = 0,
                'G' if v == 1.0 => motion = 1,
                'M' if v == 0.0 => {
                    r.pauses += 1;
                    tool += 1;
                }
                'S' if v > 0.0 => push_unique(&mut r.rpm, v),
                'F' => feed = v,
                'X' => {
                    target.x = v;
                    moved = true;
                }
                'Y' => {
                    target.y = v;
                    moved = true;
                }
                'Z' => {
                    target.z = v;
                    moved = true;
                }
                _ => {}
            }
        }
        if !moved {
            continue;
        }
        let d = (target - pos).length();
        if d < EPS {
            continue;
        }
        let tool_i = tool.min(tools.len().saturating_sub(1));
        let radius = tools.get(tool_i).map_or(0.0, |t| t.diameter / 2.0);
        let rapid = motion == 0;
        r.segs.push(Seg { a: pos, b: target, rapid, tool: tool_i });
        if rapid {
            r.rapid_length += d;
            r.seconds += d / RAPID_RATE * 60.0;
            if target.z > r.safe_z {
                r.safe_z = target.z;
            }
        } else {
            r.cut_length += d;
            if feed > EPS {
                r.seconds += d / feed * 60.0;
            }
            let xy_move = (target.xy() - pos.xy()).length() > EPS;
            if xy_move {
                push_unique(&mut r.cut_feeds, feed);
            } else if target.z < pos.z {
                push_unique(&mut r.plunge_feeds, feed);
            }
            if let Some(a) = acc.as_mut() {
                a.rep.cut_length += d;
                if pos.z >= -EPS && target.z < -EPS {
                    a.rep.entries += 1;
                    if !xy_move {
                        a.rep.vertical_entries += 1;
                        let p = target.xy();
                        if !a.holes.iter().any(|h| (*h - p).length() < 1e-3) {
                            a.holes.push(p);
                        }
                    }
                }
                if target.z < -EPS {
                    a.rep.depth = a.rep.depth.max(-target.z);
                    if xy_move {
                        push_unique(&mut a.levels_xy, -target.z);
                    } else {
                        push_unique(&mut a.levels_z, -target.z);
                    }
                }
            }
        }
        if pos.z < -EPS || target.z < -EPS {
            for p in [pos.xy(), target.xy()] {
                r.swept.include(Vec2::new(p.x - radius, p.y - radius));
                r.swept.include(Vec2::new(p.x + radius, p.y + radius));
            }
        }
        r.z_min = r.z_min.min(target.z);
        pos = target;
    }
    if let Some(a) = acc.take() {
        done.push(a.finish());
    }
    r.ops = done;
    r.alerts = alerts(&r, ops, stock);
    r
}

fn alerts(r: &FileReport, ops: &[&Operation], (w, h, t): (f64, f64, f64)) -> Vec<Check> {
    let mut v = Vec::new();
    let warn = |text: String| Check { level: Level::Warn, text };
    for (i, o) in r.ops.iter().enumerate() {
        let kind = o.kind.to_lowercase();
        let cutout = kind.starts_with("découpe") || kind.starts_with("decoupe");
        let pocket = kind.starts_with("poche");
        if cutout && t > 0.0 && (o.depth - t).abs() < 0.02 {
            v.push(warn(format!(
                "« {} » s'arrête pile à l'épaisseur du brut ({} mm) : une peau peut rester si le brut n'est pas plan, prévoir 0,1 à 0,2 mm de plus",
                o.name,
                fr(t)
            )));
        }
        // en perçage et en gravure, la plongée verticale est normale
        if (cutout || pocket) && o.vertical_entries > 0 {
            v.push(Check {
                level: Level::Info,
                text: format!(
                    "« {} » : {} sans rampe, garder une avance de plongée prudente",
                    o.name,
                    if o.vertical_entries > 1 { format!("{} plongées verticales", o.vertical_entries) } else { "1 plongée verticale".to_owned() }
                ),
            });
        }
        if let Some(op) = ops.get(i) {
            for wn in &op.warnings {
                v.push(warn(format!("« {} » : {wn}", o.name)));
            }
        }
    }
    if !r.swept.is_empty() && w > 0.0 && h > 0.0 {
        let sides = [(-r.swept.min.x, "à gauche"), (r.swept.max.x - w, "à droite"), (-r.swept.min.y, "devant"), (r.swept.max.y - h, "derrière")];
        let out: Vec<String> = sides.iter().filter(|(d, _)| *d > 0.05).map(|(d, s)| format!("{} mm {s}", fr(*d))).collect();
        if !out.is_empty() {
            v.push(warn(format!("La fraise sort du brut : {} (vérifier les brides et la table)", out.join(", "))));
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use makercraft_c2d::ToolKind;

    fn tool() -> Tool {
        Tool { number: 102, name: "Fraise".into(), kind: ToolKind::Flat, diameter: 3.175, angle: 0.0 }
    }

    #[test]
    fn reads_words_and_comments() {
        assert_eq!(words("G1 Z-1.587 F300"), vec![('G', 1.0), ('Z', -1.587), ('F', 300.0)]);
        assert_eq!(split_comment("(--- Percage : Trous ---)"), ("", Some("--- Percage : Trous ---")));
        assert_eq!(fr(1.5875), "1,59");
        assert_eq!(fr(3.0), "3");
    }

    #[test]
    fn drilling_and_cutout_are_measured() {
        let text = "(MakerCraft - essai)\nG90 G94 G17\nG21\nG0 Z10\n(--- Percage : Trous ---)\nM3 S10000\nG4 P2\nX28 Y8\nZ1\nG1 Z-1.587 F300\nG0 Z1\nZ-1.087\nG1 Z-3.1\nG0 Z1\nZ10\nX52\nZ1\nG1 Z-3.1\nG0 Z10\n(--- Decoupe : Contour ---)\nX16 Y70\nZ1\nG1 Z-2.54 F304.8\nY6 F800.1\nX40\nZ-3 F304.8\nX16 F800.1\nG0 Z10\nM5\nX0 Y0\nM2\n";
        let ops = [
            Operation { name: "Trous".into(), kind: "Perçage".into(), ..Operation::default() },
            Operation { name: "Contour".into(), kind: "Découpe".into(), warnings: vec!["aucune attache".into()], ..Operation::default() },
        ];
        let refs: Vec<&Operation> = ops.iter().collect();
        let r = analyze(text, &[tool()], &refs, (200.0, 150.0, 3.0));
        assert_eq!(r.ops.len(), 2);
        assert_eq!(r.ops[0].holes, 2);
        assert_eq!(r.ops[0].levels, vec![1.587, 3.1]);
        assert_eq!(r.ops[1].levels, vec![2.54, 3.0]);
        assert_eq!(r.ops[1].entries, 1);
        assert_eq!(r.ops[1].vertical_entries, 1);
        assert_eq!(r.rpm, vec![10000.0]);
        assert_eq!(r.cut_feeds, vec![800.1]);
        assert_eq!(r.plunge_feeds, vec![300.0, 304.8]);
        assert!((r.z_min + 3.1).abs() < 1e-9);
        assert!((r.safe_z - 10.0).abs() < 1e-9);
        assert!((r.swept.min.x - (16.0 - 1.5875)).abs() < 1e-9, "{:?}", r.swept);
        let texts: Vec<&str> = r.alerts.iter().map(|c| c.text.as_str()).collect();
        assert!(texts.iter().any(|t| t.contains("pile à l'épaisseur")), "{texts:?}");
        assert!(texts.iter().any(|t| t.contains("aucune attache")), "{texts:?}");
        assert!(texts.iter().any(|t| t.contains("1 plongée verticale")), "{texts:?}");
        assert!(!texts.iter().any(|t| t.contains("sort du brut")), "{texts:?}");
        assert!(r.seconds > 0.0);
    }
}
