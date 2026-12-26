//! Le logo comme icône : sur la fenêtre, dans la barre des tâches, dans le Dock.
//! Le dessin est celui de `installation/ecran-cnc.svg` (identité graphique du projet), retracé ici pour
//! ne pas embarquer de lecteur d'images. La fenêtre de la fausse CNC a le même sur fond encre.

use eframe::egui::IconData;
use std::sync::Arc;

pub const SVG: &str = include_str!("../../installation/ecran-cnc.svg");
/// Identifiant de fenêtre : le bureau s'en sert pour trouver l'icône et le petit écran.
pub const APP: &str = "ecran-cnc";
pub const APP_JUMEAU: &str = "ecran-cnc-jumeau";

const BLEU: [u8; 3] = [0x1B, 0x4F, 0x8A];
const ENCRE: [u8; 3] = [0x16, 0x20, 0x2B];
const BLANC: [u8; 3] = [0xFF, 0xFF, 0xFF];
const JAUNE: [u8; 3] = [0xFF, 0xB8, 0x1C];

enum Forme {
    /// x, y, largeur, hauteur, rayon des coins
    Rect(f32, f32, f32, f32, f32),
    Poly(&'static [[f32; 2]]),
}

impl Forme {
    fn contient(&self, x: f32, y: f32) -> bool {
        match *self {
            Forme::Rect(x0, y0, l, h, r) => {
                let (dx, dy) = ((x - x0 - l / 2.0).abs() - (l / 2.0 - r), (y - y0 - h / 2.0).abs() - (h / 2.0 - r));
                dx <= r && dy <= r && (dx <= 0.0 || dy <= 0.0 || dx * dx + dy * dy <= r * r)
            }
            Forme::Poly(p) => {
                let mut dedans = false;
                for i in 0..p.len() {
                    let ([ax, ay], [bx, by]) = (p[i], p[(i + 1) % p.len()]);
                    if (ay > y) != (by > y) && x < ax + (y - ay) / (by - ay) * (bx - ax) {
                        dedans = !dedans;
                    }
                }
                dedans
            }
        }
    }
}

/// Les formes du logo sur une grille de 64, du fond vers le dessus. `fond` : bleu, ou encre pour le jumeau.
fn formes(fond: [u8; 3]) -> [(Forme, [u8; 3]); 8] {
    [
        (Forme::Rect(0.0, 0.0, 64.0, 64.0, 13.0), fond),
        (Forme::Rect(7.0, 24.0, 50.0, 30.0, 4.5), BLANC),
        (Forme::Rect(13.0, 40.0, 20.0, 6.0, 0.0), JAUNE),
        (Forme::Rect(30.0, 5.0, 16.0, 41.0, 0.0), fond),
        (Forme::Rect(33.0, 5.0, 10.0, 38.0, 0.0), BLANC),
        (Forme::Poly(&[[33.0, 25.0], [43.0, 19.0], [43.0, 25.0], [33.0, 31.0]]), ENCRE),
        (Forme::Poly(&[[33.0, 35.0], [43.0, 29.0], [43.0, 35.0], [33.0, 41.0]]), ENCRE),
        (Forme::Poly(&[[35.0, 43.0], [43.0, 38.2], [43.0, 43.0]]), ENCRE),
    ]
}

/// L'icône en `cote` pixels de côté, lissée (16 points par pixel).
fn dessiner(cote: u32, fond: [u8; 3]) -> IconData {
    let formes = formes(fond);
    let mut rgba = Vec::with_capacity((cote * cote * 4) as usize);
    for py in 0..cote {
        for px in 0..cote {
            let (mut somme, mut pleins) = ([0u32; 3], 0u32);
            for s in 0..16u32 {
                let x = (px as f32 + (s % 4) as f32 / 4.0 + 0.125) * 64.0 / cote as f32;
                let y = (py as f32 + (s / 4) as f32 / 4.0 + 0.125) * 64.0 / cote as f32;
                if let Some((_, c)) = formes.iter().rev().find(|(f, _)| f.contient(x, y)) {
                    pleins += 1;
                    (0..3).for_each(|i| somme[i] += c[i] as u32);
                }
            }
            let n = pleins.max(1);
            rgba.extend([(somme[0] / n) as u8, (somme[1] / n) as u8, (somme[2] / n) as u8, (pleins * 255 / 16) as u8]);
        }
    }
    IconData { rgba, width: cote, height: cote }
}

pub fn ecran() -> Arc<IconData> {
    Arc::new(dessiner(256, BLEU))
}
pub fn jumeau() -> Arc<IconData> {
    Arc::new(dessiner(256, ENCRE))
}

/// Sur un écran installé, pose le logo et la fiche qui le relie à la fenêtre, pour la barre des tâches du bureau.
/// Rien n'est écrit ailleurs que dans une installation (`~/ecran-cnc-v2`), ni si les fichiers sont déjà bons.
#[cfg(target_os = "linux")]
pub fn poser_sur_le_bureau() {
    let Some(maison) = std::env::var_os("HOME").map(std::path::PathBuf::from) else { return };
    let racine = maison.join("ecran-cnc-v2");
    let installe = std::env::current_exe().ok().and_then(|p| p.canonicalize().ok());
    if !installe.is_some_and(|p| p.starts_with(&racine)) {
        return;
    }
    // NoDisplay : la fiche donne l'icône, sans proposer de lancer un second écran depuis le menu
    let fiche = format!(
        "[Desktop Entry]\nType=Application\nName=Écran CNC\nIcon={APP}\nExec={}/lancer.sh\nStartupWMClass={APP}\nNoDisplay=true\n",
        racine.display()
    );
    let donnees = maison.join(".local/share");
    for (chemin, contenu) in [
        (donnees.join(format!("icons/hicolor/scalable/apps/{APP}.svg")), SVG),
        (donnees.join(format!("applications/{APP}.desktop")), fiche.as_str()),
    ] {
        if std::fs::read_to_string(&chemin).is_ok_and(|c| c == contenu) {
            continue;
        }
        let _ = chemin.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(&chemin, contenu);
    }
}
#[cfg(not(target_os = "linux"))]
pub fn poser_sur_le_bureau() {}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn le_logo_est_bien_dessine() {
        let i = dessiner(64, BLEU);
        let p = |x: usize, y: usize| <[u8; 4]>::try_from(&i.rgba[(y * 64 + x) * 4..][..4]).unwrap();
        assert_eq!(p(0, 0)[3], 0, "coin arrondi : transparent");
        assert_eq!(p(3, 32), [0x1B, 0x4F, 0x8A, 255], "fond");
        assert_eq!(p(10, 30), [255, 255, 255, 255], "écran");
        assert_eq!(p(20, 43), [0xFF, 0xB8, 0x1C, 255], "matière enlevée");
        assert_eq!(p(31, 10), [0x1B, 0x4F, 0x8A, 255], "bord de la fraise");
        assert_eq!(p(38, 10), [255, 255, 255, 255], "fraise");
        assert_eq!(p(38, 26), [0x16, 0x20, 0x2B, 255], "goujure");
        assert_eq!(dessiner(64, ENCRE).rgba[(32 * 64 + 3) * 4..][..3], ENCRE, "jumeau : fond encre");
    }

    #[test]
    fn le_dessin_suit_le_fichier() {
        // si le logo du projet change, ce dessin est à refaire
        for morceau in
            ["rx=\"13\"", "M13 40h20v6H13z", "M33 25l10-6v6l-10 6z", "M35 43l8-4.8V43z", "#FFB81C", "#1B4F8A"]
        {
            assert!(SVG.contains(morceau), "{morceau}");
        }
    }
}
