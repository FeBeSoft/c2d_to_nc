//! Fenêtre « À propos » de c2d_to_nc : ses textes et son cadre. Le contenu des onglets est commun
//! aux logiciels FeBe (`a_propos.rs`, copie de `_commun\rust\a_propos.rs`).

use eframe::egui::{self, Align2, CornerRadius, Id, Margin, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle, Ui, UiBuilder, pos2, vec2};

use crate::a_propos::{self, Images, Logiciel, ONGLETS};
use crate::theme::Palette;
use crate::widgets::{self, bold, regular};

const NOM: &str = "c2d_to_nc";
const DROITS: &str = "© 2026 Emmanuel Firre";
const SITE: &str = "https://c2dtonc.fe-be.fr/";
const CONTACT: &str = "c2dtonc@fe-be.fr";
const DEPOT: &str = "https://github.com/FeBeSoft/c2d_to_nc";

const ACCROCHE: &str = "Du projet Carbide Create (.c2d) au G-code Grbl (.nc), en un glisser-déposer";

const PRESENTATION: &str = "c2d_to_nc ouvre un projet Carbide Create, vérifie ce qu'il contient (brut, dessin, parcours, outils, attaches) et écrit le G-code Grbl dans le même dossier. Il montre aussi où brider la plaque et ce que fait chaque fichier. Le G-code enregistré par Carbide Create est chiffré : c2d_to_nc ne le lit pas, il recalcule les trajectoires à partir du dessin et des réglages.

Cette version n'évoluera normalement plus : MakerCraft ouvre directement les projets .c2d, et c'est là que la suite se passe. c2d_to_nc reste téléchargeable et utilisable tel quel.

Vérifiez toujours le G-code dans un simulateur avant d'usiner.";

const ORIGINE: &str =
    "c2d_to_nc est né de là : pouvoir usiner un projet Carbide Create avec n'importe quel logiciel de pilotage Grbl, au fablab comme en classe.";

const TEXTE_DROITS: &str = "Ce programme est un logiciel libre : vous pouvez le redistribuer et/ou le modifier selon les termes de la Licence publique générale GNU (GPL) publiée par la Free Software Foundation, version 3 de la licence ou (à votre choix) toute version ultérieure.

Ce programme est distribué dans l'espoir qu'il sera utile, mais SANS AUCUNE GARANTIE, sans même la garantie implicite de QUALITÉ MARCHANDE ou d'ADÉQUATION À UN USAGE PARTICULIER. Le texte complet de la licence est dans le fichier LICENSE fourni avec le programme.

En pratique, la GPL-3 impose à toute personne qui redistribue c2d_to_nc, modifié ou non :
- de conserver les mentions de droits d'auteur (donc le nom de l'auteur) et la licence ;
- de fournir le code source, y compris de ses modifications, sous la même licence ;
- d'indiquer clairement qu'une version a été modifiée.

Marques : Carbide Create, Carbide Motion et Shapeoko appartiennent à Carbide 3D LLC. c2d_to_nc est indépendant, ni affilié à Carbide 3D ni approuvé par elle. Il lit le format des fichiers de projet à des fins d'interopérabilité, sans code ni ressource de Carbide 3D.";

const RGPD: &str = "c2d_to_nc en particulier : il ne fait aucune connexion réseau. Le projet .c2d est ouvert en lecture seule et n'est jamais modifié. Les fichiers .nc et les aperçus SVG sont écrits dans le dossier du projet, sur votre ordinateur, et n'en sortent que si vous les envoyez vous-même. Aucun réglage n'est enregistré. Les liens de cette fenêtre s'ouvrent dans votre navigateur, seulement si vous cliquez dessus.";

/// (titre, crate de Cargo.lock pour la version ou "", rôle, adresse)
const SOURCES: &[(&str, &str, &str, &str)] = &[
    ("MakerCraft", "", "Lecture des .c2d et calcul des parcours", "https://makercraft.fe-be.fr/"),
    ("Grbl", "", "Le G-code produit suit Grbl 1.1", "https://github.com/gnea/grbl"),
    ("egui / eframe", "eframe", "Bibliothèque d'interface", "https://github.com/emilk/egui"),
    ("geo", "geo", "Décalages d'outil et opérations sur les contours", "https://github.com/georust/geo"),
    ("rusqlite", "rusqlite", "Lecture du fichier de projet (SQLite)", "https://github.com/rusqlite/rusqlite"),
    ("flate2", "flate2", "Décompression des objets du projet", "https://github.com/rust-lang/flate2-rs"),
    ("rfd", "rfd", "Fenêtre de choix de fichier", "https://github.com/PolyMeilex/rfd"),
    ("Rust", "", "Langage de l'application", "https://www.rust-lang.org/"),
];

const REMERCIEMENTS: &str = "Merci à tous ceux dont le travail a rendu c2d_to_nc possible :

- Carbide 3D, pour Carbide Create ;
- les auteurs de Grbl ;
- Emil Ernerfeldt et les contributeurs d'egui / eframe ;
- les équipes de Rust et des bibliothèques citées plus haut.

Et merci à vous d'utiliser c2d_to_nc.";

const MISES_A_JOUR: &str = "c2d_to_nc n'évoluera normalement plus. S'il fallait une correction, elle serait publiée sur c2dtonc.fe-be.fr et sur GitHub. Rien n'est vérifié automatiquement : pour mettre à jour, fermer c2d_to_nc et remplacer c2d_to_nc.exe par le nouveau.";

const TEXTE_CONTACT: &str = "Une question, ou un projet .c2d mal lu : écrivez à l'adresse de c2d_to_nc. Pour un défaut, joignez si possible le fichier .c2d et les informations de version, et dites ce que vous attendiez. Pour tout le reste, utilisez l'adresse principale FeBe.";

fn infos_version() -> String {
    format!(
        "c2d_to_nc {}\neframe/egui {}\nSystème : {} {}",
        env!("CARGO_PKG_VERSION"),
        a_propos::version_de("eframe"),
        std::env::consts::OS,
        std::env::consts::ARCH
    )
}

/// Photo de l'auteur, commune aux logiciels FeBe.
pub fn photo(ctx: &egui::Context) -> Option<TextureHandle> {
    let img = image::load_from_memory(a_propos::AUTEUR_JPG).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let img = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    Some(ctx.load_texture("auteur", img, egui::TextureOptions::LINEAR))
}

/// Ouvre la fenêtre sur l'onglet `onglet` ; renvoie l'onglet à garder, ou rien si on la ferme.
pub fn fenetre(ctx: &egui::Context, onglet: usize, pal: &Palette, logo: Option<&TextureHandle>, photo: Option<&TextureHandle>) -> Option<usize> {
    let ecran = ctx.content_rect();
    let taille = vec2((ecran.width() - 80.0).min(840.0), (ecran.height() - 80.0).min(620.0));
    let cadre = egui::Frame::new()
        .fill(pal.card)
        .stroke(Stroke::new(1.0, pal.pill_line))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(20));
    let mut choix = onglet;
    let mut fermer = false;
    let rep = egui::Modal::new(Id::new("a-propos")).frame(cadre).show(ctx, |ui| {
        let (r, _) = ui.allocate_exact_size(taille, Sense::hover());
        ui.painter().text(r.left_top(), Align2::LEFT_TOP, "À propos", bold(19.0), pal.text);
        choix = barre(ui, Rect::from_min_size(pos2(r.left(), r.top() + 36.0), vec2(r.width(), 34.0)), onglet, pal);
        // contenu : chaque onglet gère son défilement
        let corps = Rect::from_min_max(pos2(r.left(), r.top() + 84.0), pos2(r.right(), r.bottom() - 56.0));
        let mut child = ui.new_child(UiBuilder::new().max_rect(corps).id_salt(("a-propos-corps", choix)));
        child.set_clip_rect(corps.expand(2.0));
        contenu(&mut child, choix, pal, logo, photo);
        let b = Rect::from_min_size(pos2(r.right() - 120.0, r.bottom() - 40.0), vec2(120.0, 40.0));
        fermer = widgets::neutral_button(ui, b, "Fermer", bold(14.0), pal).clicked();
    });
    (!fermer && !rep.should_close()).then_some(choix)
}

/// Barre d'onglets, sur toute la largeur ; renvoie l'onglet choisi.
fn barre(ui: &Ui, r: Rect, actif: usize, pal: &Palette) -> usize {
    let p = ui.painter();
    p.hline(r.x_range(), r.bottom(), Stroke::new(1.0, pal.pill_line));
    let font = regular(14.0);
    let largeurs: Vec<f32> = ONGLETS.iter().map(|t| widgets::text_width(p, t, &font)).collect();
    // la place restante est partagée : la barre ne dépasse jamais la fenêtre
    let marge = ((r.width() - largeurs.iter().sum::<f32>()) / ONGLETS.len() as f32).min(30.0);
    let mut x = r.left();
    let mut choix = actif;
    for (i, (nom, l)) in ONGLETS.iter().zip(largeurs).enumerate() {
        let b = Rect::from_min_size(pos2(x, r.top()), vec2(l + marge, r.height()));
        x = b.right();
        let resp = widgets::hit(ui, b, nom, true);
        let couleur = if i == actif {
            pal.accent_text
        } else if resp.hovered() {
            pal.text
        } else {
            pal.weak
        };
        p.text(b.center(), Align2::CENTER_CENTER, *nom, font.clone(), couleur);
        if i == actif {
            p.hline(b.x_range(), r.bottom(), Stroke::new(2.5, pal.accent));
        }
        if resp.has_focus() {
            p.rect_stroke(b.shrink(2.0), CornerRadius::same(6), Stroke::new(1.0, pal.accent), StrokeKind::Inside);
        }
        if resp.clicked() {
            choix = i;
        }
    }
    choix
}

fn contenu(ui: &mut Ui, onglet: usize, pal: &Palette, logo: Option<&TextureHandle>, photo: Option<&TextureHandle>) {
    let version = concat!("v", env!("CARGO_PKG_VERSION"));
    let infos = infos_version();
    let l = Logiciel {
        nom: NOM,
        version,
        droits: DROITS,
        site: SITE,
        contact: CONTACT,
        depot: DEPOT,
        biblio: "eframe",
        accroche: ACCROCHE,
        presentation: PRESENTATION,
        origine: ORIGINE,
        texte_droits: TEXTE_DROITS,
        rgpd: RGPD,
        sources: SOURCES,
        remerciements: REMERCIEMENTS,
        mises_a_jour: MISES_A_JOUR,
        verification: false,
        texte_contact: TEXTE_CONTACT,
        infos_version: &infos,
    };
    let theme =
        a_propos::Theme { texte: pal.text, gris: pal.weak2, lien: pal.accent_text, cadre: pal.window, trait_: pal.pill_line, survol: pal.pill };
    a_propos::afficher(ui, onglet, &l, &theme, &Images { logo, photo }, &mut |ui| lien_makercraft(ui, pal));
}

/// Complément de l'onglet « Le logiciel » : où trouver la suite.
fn lien_makercraft(ui: &mut Ui, pal: &Palette) {
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new("La suite :").size(13.5).color(pal.weak2));
        ui.hyperlink_to(RichText::new("makercraft.fe-be.fr").size(13.5).color(pal.accent_text), "https://makercraft.fe-be.fr/");
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn textes_selon_la_regle_febe() {
        for t in [ACCROCHE, PRESENTATION, ORIGINE, TEXTE_DROITS, RGPD, REMERCIEMENTS, MISES_A_JOUR, TEXTE_CONTACT] {
            assert!(!t.contains(['\u{2014}', '\u{2013}']), "tiret long dans : {t}");
        }
        for (nom, biblio, _, adresse) in SOURCES {
            assert!(adresse.starts_with("https://"), "{nom}");
            assert!(biblio.is_empty() || a_propos::version_de(biblio) != "?", "{nom} : version absente");
        }
    }
}
