//! Les écrans : un fichier par écran. Ici, ce qu'ils partagent, et le choix de l'écran à montrer.

mod accueil;
mod configurations;
mod connexion;
mod deplacement;
mod fichiers;
mod journal;
mod parametres;
mod preparation;
mod telephone;
mod usinage;
mod veille;

use super::base::*;
use super::{App, Page, CENTRE};
use crate::trois_d::Clip;
use chrono::{Local, Timelike};
use ecran_cnc_coeur::calibrage::Etape;
use ecran_cnc_coeur::configs::{self, ecarts, quand, Resultat};
use ecran_cnc_coeur::etat::{fr, Etat, Flux, Machine};
use ecran_cnc_coeur::gcode::Fichier;
use ecran_cnc_coeur::maj::{Suivi, REDEMARRER, VERSION};
use ecran_cnc_coeur::Commande;
use eframe::egui::{pos2, vec2, Align2, Color32, Pos2, Rect, Shape, Stroke};
use eframe::Frame;
use std::sync::Arc;
use std::time::Duration;

const PLEIN: Rect = Rect { min: Pos2::ZERO, max: Pos2 { x: 800.0, y: 480.0 } };
pub(in crate::ui) const GAUCHE: Align2 = Align2::LEFT_CENTER;
const HAUT: Align2 = Align2::LEFT_TOP;
const DROITE: Align2 = Align2::RIGHT_CENTER;
const ETAPES: [&str; 6] = ["Home", "Pièce", "Zéro X et Y", "Fraise", "Palpage du Z", "Cale et pince"];

const SOMBRE: Color32 = Color32::from_rgb(0x2B, 0x3A, 0x49);
pub(in crate::ui) const SUR_BLEU: Style = style(BLANC, ENCRE, 32.0);
const CONTOUR: Style = style(Color32::TRANSPARENT, BLANC, 32.0).bord(BLANC);
pub(in crate::ui) const BARRE: Style = style(ENCRE, BLANC, 22.0);
const REPRENDRE: Style = style(VERT, BLANC, 36.0).jauge(VERT_NUIT);
const ARRETER: Style = style(BLANC, ROUGE_TEXTE, 34.0).jauge(ROUGE_PALE);

fn eteint(s: Style, actif: bool) -> Style {
    if actif {
        s
    } else {
        Style { fond: Color32::from_rgb(0x5C, 0x82, 0xAC), texte: BLANC, bord: None, ..s }
    }
}
fn heure() -> String {
    let h = Local::now();
    format!("{}:{:02}", h.hour(), h.minute())
}
/// Une part de roue aux coins arrondis, avec un écart constant entre voisines.
fn part(t: &Toile, m: Pos2, axe: f32, demi: f32, dedans: f32, dehors: f32, c: Color32) {
    use eframe::egui::{Mesh, Vec2};
    const RAYON: f32 = 9.0;
    const ECART: f32 = 2.5;
    let bord = |r: f32| demi - ((ECART + RAYON) / r).asin();
    let mut p = Vec::new();
    let mut arc = |centre: Pos2, r: f32, a: f32, b: f32, n: usize| {
        p.extend((0..=n).map(|i| centre + Vec2::angled(a + (b - a) * i as f32 / n as f32) * r))
    };
    let (re, ri) = (dehors - RAYON, dedans + RAYON);
    let (ae, ai) = (bord(re), bord(ri));
    let droit = std::f32::consts::FRAC_PI_2;
    arc(m, dehors, axe - ae, axe + ae, 16);
    arc(m + Vec2::angled(axe + ae) * re, RAYON, axe + ae, axe + demi + droit, 6);
    arc(m + Vec2::angled(axe + ai) * ri, RAYON, axe + demi + droit, axe + ai + 2.0 * droit, 6);
    arc(m, dedans, axe + ai, axe - ai, 10);
    arc(m + Vec2::angled(axe - ai) * ri, RAYON, axe - ai - 2.0 * droit, axe - demi - droit, 6);
    arc(m + Vec2::angled(axe - ae) * re, RAYON, axe - demi - droit, axe - ae, 6);
    let mut f = Mesh::default();
    f.colored_vertex(m + Vec2::angled(axe) * (dedans + dehors) / 2.0, c);
    let n = p.len() as u32;
    for (i, q) in p.iter().enumerate() {
        f.colored_vertex(*q, c);
        f.add_triangle(0, i as u32 + 1, (i as u32 + 1) % n + 1);
    }
    t.forme(Shape::mesh(f));
    // le trait lisse le bord, que le remplissage laisse en escalier
    t.forme(Shape::closed_line(p, Stroke::new(1.2, c)));
}
/// Une pointe de flèche pleine, tournée vers `u`.
fn fleche(t: &Toile, m: Pos2, u: eframe::egui::Vec2, k: f32, c: Color32) {
    let v = u.rot90();
    t.forme(Shape::convex_polygon(
        vec![m + u * k, m - u * k * 0.5 + v * k * 0.8, m - u * k * 0.5 - v * k * 0.8],
        c,
        Stroke::NONE,
    ));
}
/// Date d'un fichier, dite simplement.
fn age(d: std::time::SystemTime) -> String {
    let d = chrono::DateTime::<Local>::from(d);
    match (Local::now().date_naive() - d.date_naive()).num_days() {
        0 => d.format("Aujourd’hui, %Hh%M").to_string(),
        1 => d.format("Hier, %Hh%M").to_string(),
        _ => quand(&d.format("%Y-%m-%dT%H:%M").to_string()),
    }
}
fn alarme(code: &str) -> &'static str {
    match code {
        "1" => "Une fin de course a été touchée.",
        "2" => "Le déplacement demandé sort de la machine.",
        "3" => "La machine a été arrêtée en plein mouvement.",
        "4" => "Le palpeur était déjà en contact avant de descendre.",
        "5" => "La fraise n’a pas touché la cale.",
        "6" | "7" => "Le Home a été interrompu.",
        "8" => "Le Home a échoué : une fin de course reste appuyée.",
        "9" => "Le Home a échoué : une fin de course n’a pas été trouvée.",
        "Homing" => "La carte a redémarré pendant l’usinage : il est arrêté.",
        _ => "La machine est bloquée.",
    }
}

#[derive(Clone, Copy)]
enum Icone {
    Croix,
    Haut,
    Cible,
    Telephone,
    Fiche,
    Curseurs,
    Dossier,
}
fn icone(t: &Toile, i: Icone, m: Pos2, c: Color32) {
    let s = Stroke::new(3.2, c);
    let l = |p: &[(f32, f32)]| t.forme(Shape::line(p.iter().map(|&(x, y)| m + vec2(x, y)).collect(), s));
    let cercle = |x: f32, y: f32, r: f32, plein: bool| {
        t.forme(if plein {
            Shape::circle_filled(m + vec2(x, y), r, c)
        } else {
            Shape::circle_stroke(m + vec2(x, y), r, s)
        })
    };
    match i {
        Icone::Croix => {
            l(&[(-16., 0.), (16., 0.)]);
            l(&[(0., -16.), (0., 16.)]);
            for (a, b) in [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)] {
                l(&[
                    (16. * a - 5. * a - 5. * b, 16. * b - 5. * b - 5. * a),
                    (16. * a, 16. * b),
                    (16. * a - 5. * a + 5. * b, 16. * b - 5. * b + 5. * a),
                ]);
            }
        }
        Icone::Haut => {
            l(&[(-15., -15.), (15., -15.)]);
            l(&[(0., 16.), (0., -8.)]);
            l(&[(-9., 1.), (0., -8.), (9., 1.)]);
        }
        Icone::Cible => {
            cercle(0., 0., 10., false);
            for (a, b) in [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)] {
                l(&[(6. * a, 6. * b), (17. * a, 17. * b)]);
            }
        }
        Icone::Telephone => {
            l(&[(-10., -17.), (10., -17.), (10., 17.), (-10., 17.), (-10., -18.6)]);
            l(&[(-3., 11.), (3., 11.)]);
        }
        Icone::Fiche => {
            l(&[(-13., -16.), (6., -16.), (13., -9.), (13., 16.), (-13., 16.), (-13., -17.6)]);
            l(&[(-6., -3.), (6., -3.)]);
            l(&[(-6., 6.), (6., 6.)]);
        }
        Icone::Dossier => {
            l(&[(-15., -11.), (-4., -11.), (0., -6.), (15., -6.), (15., 12.), (-15., 12.), (-15., -12.6)]);
        }
        Icone::Curseurs => {
            for (y, x) in [(-11., 6.), (0., -7.), (11., 3.)] {
                l(&[(-16., y), (16., y)]);
                cercle(x, y, 5.2, true);
            }
        }
    }
}

impl App {
    /// L'état de la machine passe avant la page choisie.
    pub(in crate::ui) fn vue(&mut self, t: &mut Toile, f: &mut Frame, e: &Etat) {
        if self.page != Page::Journal {
            self.journal_tel = false;
            self.service_journal = None;
        }
        // le téléphone et les paramètres servent aussi quand la CNC est éteinte
        let annexe = matches!(self.page, Page::Telephone | Page::Parametres | Page::Journal) && e.alarme.is_none();
        if !e.lien && !annexe {
            return self.vue_absente(
                t,
                "gSender ne répond pas",
                "Si la machine tourne, utilisez l’arrêt d’urgence. Sinon, relancez gSender.",
            );
        }
        if e.port.is_none() && !annexe {
            return self.vue_deconnectee(t, e);
        }
        if let Some(c) = e.calibrage.as_ref().filter(|_| e.port.is_some()) {
            // pendant la mesure, l'alarme du capteur est attendue ; ailleurs, elle arrête tout
            let attendue = matches!(c.etape, Etape::Mesure | Etape::Oeil | Etape::Retour) || e.alarme.is_none();
            if attendue {
                return self.vue_calibrage(t, e, c);
            }
            self.faire(Commande::AbandonnerCalibrage);
        }
        // « Homing » est l'état normal d'une carte qui vient de s'allumer, sauf en plein usinage :
        // c'est alors qu'elle a redémarré (arrêt d'urgence, coupure), et l'usinage est perdu.
        if e.alarme.as_deref().is_some_and(|a| a != "Homing" || e.usine()) && e.home_en_cours.is_none() {
            return self.vue_alarme(t, e);
        }
        if e.usine() {
            return self.vue_travail(t, f, e);
        }
        if e.home_en_cours.is_some() || e.palpage.as_ref().is_some_and(|p| p.lance_ici) {
            return self.vue_mouvement(t, f, e);
        }
        if e.mach == Machine::Hold || e.mach == Machine::Door {
            return self.vue_attente(t);
        }
        if e.fini.is_some() && !annexe {
            return self.vue_fini(t, e);
        }
        match self.page {
            Page::Accueil => self.vue_accueil(t, f, e),
            Page::Preparer => self.vue_preparer(t, f, e),
            Page::Deplacer(zero) => self.vue_deplacer(t, e, zero),
            Page::Configs => self.vue_configs(t, e),
            Page::Fichiers => self.vue_fichiers(t, f, e),
            Page::Telephone => self.vue_telephone(t),
            Page::Parametres => self.vue_parametres(t, e),
            Page::Limites => self.vue_limites(t, e),
            Page::Journal => self.vue_journal(t),
        }
    }

    pub(in crate::ui) fn entete(&mut self, t: &mut Toile, titre: &str) {
        t.aplat(PLEIN, FOND, 0);
        t.titre(24.0, 26.0, titre, 34.0, ENCRE);
        if t.bouton("Retour", r(652.0, 20.0, 124.0, 56.0), "Retour", BARRE, true) {
            self.page = Page::Accueil;
        }
    }
}

impl Toile<'_> {
    /// Bouton long dans la barre du haut, sans la ligne d'aide.
    fn tenir_court(&mut self, id: &str, q: Rect, s: Style, actif: bool) -> bool {
        let oui = self.appui_long(id, q, s, TENIR, actif);
        self.libelle(q, id, None, s);
        oui
    }
}
