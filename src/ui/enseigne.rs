//! L'écran de démarrage : une fraise taille l'enseigne, puis une cote de dessin industriel la souligne.
//! Le texte se lit dans enseigne.txt, à côté des paramètres : première ligne en grand, deuxième dans la cote.

use super::base::*;
use super::{App, CENTRE};
use crate::etat::Etat;
use eframe::egui::{pos2, vec2, Color32, Pos2, Rect, Shape, Stroke};
use std::time::{Duration, Instant};

const TAILLE_S: f32 = 1.5;
const COTE_S: f32 = 0.55;
const FIN_S: f32 = 3.0;
/// Bas des grandes lettres.
const SOL: f32 = 272.0;
const ACIER: Color32 = Color32::from_rgb(0xC3, 0xCE, 0xD9);
const ACIER_SOMBRE: Color32 = Color32::from_rgb(0x6B, 0x78, 0x85);

pub struct Enseigne {
    grand: String,
    petit: String,
    debut: Option<Instant>,
}

impl Enseigne {
    /// `None` dans les essais automatiques, sauf s'ils demandent l'écran de démarrage.
    pub fn lire() -> Option<Self> {
        if cfg!(feature = "essai") && std::env::var_os("ENSEIGNE").is_none() {
            return None;
        }
        let t = std::fs::read_to_string(crate::reglages::chemin().with_file_name("enseigne.txt")).unwrap_or_default();
        Some(Self::depuis(&t))
    }
    fn depuis(t: &str) -> Self {
        let mut l = t.trim_start_matches('\u{feff}').lines().map(|l| l.trim().chars().filter(|c| !c.is_control()).take(40).collect::<String>()).filter(|l| !l.is_empty());
        match l.next() {
            Some(grand) => Enseigne { grand, petit: l.next().unwrap_or_default(), debut: None },
            None => Enseigne { grand: "CNC".into(), petit: "Atelier".into(), debut: None },
        }
    }
}

/// Départ et arrivée en douceur.
fn doux(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl App {
    /// Vrai tant que l'écran de démarrage est affiché. Un appui, ou une machine déjà occupée, le ferme.
    pub(super) fn vue_enseigne(&mut self, t: &mut Toile, e: &Etat) -> bool {
        let Some(s) = &mut self.enseigne else { return false };
        // compté depuis la première image affichée, pas depuis le lancement
        let mut h = s.debut.get_or_insert_with(Instant::now).elapsed().as_secs_f32();
        let occupee = e.usine() || !matches!(e.mach.as_str(), "" | "Idle" | "Sleep");
        let tout = Rect::from_min_size(Pos2::ZERO - t.o, t.ui.ctx().content_rect().size());
        if h > FIN_S || occupee || t.touche("Passer", tout, true).0 {
            self.enseigne = None;
            return false;
        }
        super::essai::titre("Démarrage");
        if !self.p.anime {
            h = h.max(TAILLE_S + COTE_S);
        }
        t.ui.ctx().request_repaint_after(Duration::from_millis(16));
        t.aplat(tout, ENCRE, 0);

        // le nom, aussi grand que possible
        let large = |n: &str, p: P, taille: f32| t.ui.painter().layout_no_wrap(n.into(), police(p, taille), BLANC).size().x;
        let taille = (190.0 * 640.0 / large(&s.grand, P::EtroitGras, 190.0).max(1.0)).clamp(40.0, 190.0);
        let l = large(&s.grand, P::EtroitGras, taille);
        let (a, b) = (400.0 - l / 2.0, 400.0 + l / 2.0);
        let g = t.ui.painter().layout_no_wrap(s.grand.clone(), police(P::EtroitGras, taille), BLANC);
        // la ligne de base de Barlow est à 1 em du haut de la ligne
        let haut = SOL - g.rows.first().and_then(|r| r.glyphs.first()).map_or(taille, |g| g.pos.y);
        let x = a - 30.0 + (l + 60.0) * doux(h / TAILLE_S);
        let coupe = t.ui.painter().with_clip_rect(Rect::from_min_max(pos2(0.0, 0.0), pos2(x, 480.0)).translate(t.o));
        coupe.galley(pos2(a, haut) + t.o, g, BLANC);

        // la fraise descend, taille, puis remonte
        if h < TAILLE_S + 0.35 {
            let leve = 340.0 * doux((h - TAILLE_S + 0.05) / 0.4);
            fraise(t, x, SOL - leve, h);
            if h < TAILLE_S {
                copeaux(t, x, h, a, b);
            }
        }

        // la cote s'ouvre depuis le milieu
        let k = doux((h - TAILLE_S + 0.1) / COTE_S);
        if k > 0.0 {
            let y = SOL + 74.0;
            let voile = |c: Color32| c.gamma_multiply(k);
            let vide = if s.petit.is_empty() { 0.0 } else { large(&s.petit, P::Demi, 42.0) / 2.0 + 22.0 };
            t.ligne(400.0, y, CENTRE, &s.petit, P::Demi, 42.0, voile(BLANC), 720.0);
            let demi = l / 2.0;
            for sens in [-1.0, 1.0] {
                let trait_ = Stroke::new(2.0, JAUNE);
                if demi > vide + 24.0 {
                    let bout = 400.0 + sens * (vide + (demi - vide) * k);
                    t.forme(Shape::line_segment([pos2(400.0 + sens * vide, y), pos2(bout - sens * 14.0 * k, y)], trait_));
                    t.forme(Shape::convex_polygon(vec![pos2(bout, y), pos2(bout - sens * 18.0, y - 5.5), pos2(bout - sens * 18.0, y + 5.5)], voile(JAUNE), Stroke::NONE));
                }
                if demi > vide {
                    let bord = 400.0 + sens * demi;
                    t.forme(Shape::line_segment([pos2(bord, SOL + 16.0), pos2(bord, SOL + 16.0 + 72.0 * k)], Stroke::new(2.0, voile(ACIER_SOMBRE))));
                }
            }
        }
        true
    }
}

/// Une fraise deux tailles vue de côté, la pointe en `y`.
fn fraise(t: &Toile, x: f32, y: f32, h: f32) {
    let (r_, goujures) = (17.0, 150.0);
    let corps = Rect::from_min_max(pos2(x - r_, y - goujures), pos2(x + r_, y));
    let queue = Rect::from_min_max(pos2(x - r_, y - 420.0), pos2(x + r_, y - goujures));
    t.aplat(queue.expand2(vec2(5.0, 0.0)), ENCRE, 0);
    t.aplat(corps.expand2(vec2(5.0, 0.0)), ENCRE, 0);
    t.aplat(queue, ACIER, 0);
    t.aplat(Rect::from_min_max(pos2(x + 5.0, queue.min.y), queue.max), ACIER_SOMBRE.lerp_to_gamma(ACIER, 0.45), 0);
    t.aplat(Rect::from_min_max(pos2(x - 10.0, queue.min.y), pos2(x - 5.0, queue.max.y)), BLANC, 0);
    t.aplat(corps, ACIER_SOMBRE, 0);
    // les hélices défilent : la fraise tourne
    let coupe = t.ui.painter().with_clip_rect(corps.translate(t.o));
    let pas = 38.0;
    let mut z = corps.min.y - 60.0 + (h * 260.0) % pas;
    while z < y + 40.0 {
        let q = |dx: f32, dz: f32| pos2(x + dx, z + dz) + t.o;
        coupe.add(Shape::convex_polygon(vec![q(-r_, 34.0), q(r_, 0.0), q(r_, 17.0), q(-r_, 51.0)], ACIER, Stroke::NONE));
        coupe.line_segment([q(-r_, 34.0), q(r_, 0.0)], Stroke::new(2.5, BLANC));
        z += pas;
    }
}
/// Quelques copeaux jaunes, projetés du côté déjà taillé.
fn copeaux(t: &Toile, x: f32, h: f32, a: f32, b: f32) {
    if x < a || x > b {
        return;
    }
    for i in 0..9 {
        let n = i as f32;
        let vie = (h * 2.6 + n * 0.37).fract();
        let vx = -40.0 - 23.0 * ((n * 2.3).sin() + 1.0);
        let p = pos2(x - 18.0 + vx * vie, SOL - 8.0 - (70.0 + 12.0 * n) * vie + 150.0 * vie * vie);
        let (s, c) = (h * 9.0 + n).sin_cos();
        t.forme(Shape::line_segment([p - vec2(c, s) * 4.5, p + vec2(c, s) * 4.5], Stroke::new(3.0, JAUNE.gamma_multiply(1.0 - vie * vie))));
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn texte_de_l_enseigne() {
        let e = Enseigne::depuis("\u{feff}  ATELIER \r\n\r\nMécanique\r\nignoré");
        assert_eq!((e.grand.as_str(), e.petit.as_str()), ("ATELIER", "Mécanique"));
        assert_eq!(Enseigne::depuis("SEUL").petit, "");
        assert_eq!(Enseigne::depuis(" \n").grand, "CNC");
    }
}
