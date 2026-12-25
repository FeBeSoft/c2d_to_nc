# c2d_to_nc

<img src="assets/c2d_to_nc-256.png" alt="Icône de c2d_to_nc" width="128" align="right">

[![CI](https://github.com/FeBeSoft/c2d_to_nc/actions/workflows/ci.yml/badge.svg)](https://github.com/FeBeSoft/c2d_to_nc/actions/workflows/ci.yml)

Petite application de bureau : on glisse un projet Carbide Create (`.c2d`) dans la fenêtre,
elle vérifie son contenu et écrit le G-code Grbl (`.nc`) dans le même dossier que le projet.

Pensée pour le fablab et la classe : un coup d'œil suffit pour voir si le projet est prêt
(brut, dessin, parcours, outils, attaches), et le G-code produit s'envoie avec n'importe quel
logiciel de pilotage Grbl (Candle, Universal G-Code Sender, LaserGRBL, Carbide Motion…).

<table>
  <tr>
    <td><img src="assets/screenshots/sombre.png" alt="c2d_to_nc, thème sombre" width="380"></td>
    <td><img src="assets/screenshots/clair.png" alt="c2d_to_nc, thème clair" width="380"></td>
  </tr>
  <tr>
    <td align="center">Thème sombre</td>
    <td align="center">Thème clair</td>
  </tr>
</table>

> **Outil indépendant, non affilié à Carbide 3D LLC.** Carbide Create, Carbide Motion et
> Shapeoko sont des marques de Carbide 3D LLC. c2d_to_nc lit le format des fichiers de projet
> à des fins d'interopérabilité ; il n'utilise aucun code ni aucune ressource de Carbide 3D.

## Version finale

c2d_to_nc n'évoluera normalement plus : [MakerCraft](https://makercraft.fe-be.fr) ouvre
directement les projets `.c2d`, et c'est là que la suite se passe. Cette version reste
téléchargeable et utilisable telle quelle.

*c2d_to_nc is not expected to evolve further: [MakerCraft](https://makercraft.fe-be.fr) opens
`.c2d` projects directly. This version stays available and works on its own.*

## Utilisation

- glisser un fichier `.c2d` dans la fenêtre, sur l'icône de l'exécutable, ou cliquer sur « Ouvrir… » ;
- lire les tuiles : vert = prêt, orange = avertissement, rouge = manquant ; le détail
  s'affiche au survol ;
- choisir les options de sortie puis « Exporter les .nc » ;
- un autre projet s'ouvre avec « Ouvrir… » ou en le glissant n'importe où dans la fenêtre.

Sortie :

- **un fichier par parcours** (par défaut), nommés `projet - 1 - T302 - VCarve 1.nc`,
  `projet - 2 - T102 - Drilling Toolpath 1.nc`, etc. ; quand un fichier suit un autre fait
  avec le même outil, son en-tête dit de ne pas refaire le zéro ;
- ou **un fichier unique** (option « Fichier unique (M0) ») avec une pause `M0` à chaque changement d'outil ;
- **aperçus SVG** (par défaut) : tout le travail, chaque fichier, et le schéma des zones de bridage.

À droite, les **zones de bridage** montrent où l'outil ne passe jamais (vert) et où il usine ou
passe (rouge). On peut y saisir un débit plus grand que celui du projet, par ses dimensions ou
par ses marges : les cotes et le point de départ X0 Y0 suivent, les `.nc` ne changent pas.

Un clic sur un fichier de la liste « Sortie » affiche son **analyse**, relue dans le `.nc`
produit (zone usinée, profondeurs, avances, durée, alertes, vue de dessus) ; en décochant
« Analyse », on lit le `.nc` lui-même. Un second clic revient aux zones de bridage.

<img src="assets/screenshots/bridage.png" alt="Zones de bridage" width="560">

Le G-code est du Grbl 1.1 en ASCII strict. Zéro : X0 Y0 au coin avant gauche du brut,
Z0 sur le dessus du brut. La durée affichée est une estimation, hors changements d'outil.

### Ce qui est recalculé

Le G-code que Carbide Create enregistre dans le projet est chiffré : c2d_to_nc ne le lit pas.
Il reprend le dessin, les outils et les réglages de chaque parcours, puis recalcule les
trajectoires lui-même.

| Parcours Carbide Create | Prise en charge |
|---|---|
| Découpe (contour) | oui, intérieur / extérieur / sur le trait, passes successives |
| Poche | oui |
| Perçage | oui, avec débourrage |
| V-carve | approché : gravure sur le trait à profondeur fixe (pas de V à profondeur variable) |
| Attaches (tabs) | non reproduites : un avertissement invite à brider les pièces |
| Autres types | ignorés, avec un avertissement |

<img src="assets/screenshots/parcours.png" alt="Parcours recalculés par c2d_to_nc (aperçu SVG)" width="760">

<sub>Aperçu SVG des parcours recalculés pour le projet d'exemple (option « Aperçu SVG »).</sub>

**Vérifier le G-code dans un simulateur (Candle, NC Viewer…) avant d'usiner.** Dans les découpes et
les poches, la fraise plonge droit dans la matière. Le programme ne connaît ni les courses de la
machine ni la place des brides.

## Compilation

Rust 1.95 ou plus récent (édition 2024).

```
cargo build --release          # target/release/c2d_to_nc(.exe)
cargo test
cargo clippy --all-targets -- -D warnings
```

Sous Windows, l'icône et les informations de version sont intégrées à l'exécutable si l'outil
de ressources (`rc.exe`, fourni avec Visual Studio Build Tools) est présent.

## Organisation

```
apps/c2d_to_nc/   l'application (egui) : interface, tuiles, thèmes sombre et clair
crates/ext/c2d/   lecture des projets .c2d (formes, calques, outils, parcours)
crates/ext/cam/   calcul des trajectoires et écriture du G-code Grbl
crates/core/      géométrie de base, contrat d'extension
assets/           icône de l'application
```

Les crates `makercraft-*` viennent du projet MakerCraft, dont c2d_to_nc est une application
autonome.

## Remerciements / Credits

Merci à tous ceux dont le travail a rendu c2d_to_nc possible / Thanks to everyone whose work made c2d_to_nc possible:

- Carbide 3D, pour Carbide Create et le format .c2d
- [Grbl](https://github.com/gnea/grbl)
- Emil Ernerfeldt et les contributeurs d'[egui / eframe](https://github.com/emilk/egui)
- l'équipe de Rust

## Licence

GPL-3.0-or-later (voir [`LICENSE`](LICENSE)).
