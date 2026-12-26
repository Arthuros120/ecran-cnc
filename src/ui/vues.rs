//! Les écrans.

use super::base::*;
use super::{App, Page, CENTRE};
use ecran_cnc_coeur::calibrage::Etape;
use ecran_cnc_coeur::configs::{self, ecarts, quand, Resultat};
use ecran_cnc_coeur::etat::{Etat, Flux, Machine, fr};
use ecran_cnc_coeur::Commande;
use ecran_cnc_coeur::gcode::Fichier;
use ecran_cnc_coeur::maj::{Suivi, REDEMARRER, VERSION};
use crate::trois_d::Clip;
use chrono::{Local, Timelike};
use eframe::egui::{pos2, vec2, Align2, Color32, Pos2, Rect, Shape, Stroke};
use eframe::Frame;
use std::sync::Arc;
use std::time::Duration;

const PLEIN: Rect = Rect { min: Pos2::ZERO, max: Pos2 { x: 800.0, y: 480.0 } };
pub(super) const GAUCHE: Align2 = Align2::LEFT_CENTER;
const HAUT: Align2 = Align2::LEFT_TOP;
const DROITE: Align2 = Align2::RIGHT_CENTER;
const ETAPES: [&str; 6] = ["Home", "Pièce", "Zéro X et Y", "Fraise", "Palpage du Z", "Cale et pince"];

const SOMBRE: Color32 = Color32::from_rgb(0x2B, 0x3A, 0x49);
pub(super) const SUR_BLEU: Style = style(BLANC, ENCRE, 32.0);
const CONTOUR: Style = style(Color32::TRANSPARENT, BLANC, 32.0).bord(BLANC);
pub(super) const BARRE: Style = style(ENCRE, BLANC, 22.0);
const REPRENDRE: Style = style(VERT, BLANC, 36.0).jauge(VERT_NUIT);
const ARRETER: Style = style(BLANC, ROUGE_TEXTE, 34.0).jauge(ROUGE_PALE);

fn eteint(s: Style, actif: bool) -> Style {
    if actif { s } else { Style { fond: Color32::from_rgb(0x5C, 0x82, 0xAC), texte: BLANC, bord: None, ..s } }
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
    let mut arc = |centre: Pos2, r: f32, a: f32, b: f32, n: usize| p.extend((0..=n).map(|i| centre + Vec2::angled(a + (b - a) * i as f32 / n as f32) * r));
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
    t.forme(Shape::convex_polygon(vec![m + u * k, m - u * k * 0.5 + v * k * 0.8, m - u * k * 0.5 - v * k * 0.8], c, Stroke::NONE));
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
    let cercle = |x: f32, y: f32, r: f32, plein: bool| t.forme(if plein { Shape::circle_filled(m + vec2(x, y), r, c) } else { Shape::circle_stroke(m + vec2(x, y), r, s) });
    match i {
        Icone::Croix => {
            l(&[(-16., 0.), (16., 0.)]);
            l(&[(0., -16.), (0., 16.)]);
            for (a, b) in [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)] {
                l(&[(16. * a - 5. * a - 5. * b, 16. * b - 5. * b - 5. * a), (16. * a, 16. * b), (16. * a - 5. * a + 5. * b, 16. * b - 5. * b + 5. * a)]);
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
    pub(super) fn vue(&mut self, t: &mut Toile, f: &mut Frame, e: &Etat) {
        // le téléphone et les paramètres servent aussi quand la CNC est éteinte
        let annexe = matches!(self.page, Page::Telephone | Page::Parametres) && e.alarme.is_none();
        if !e.lien && !annexe {
            return self.vue_absente(t, "gSender ne répond pas", "Si la machine tourne, utilisez l’arrêt d’urgence. Sinon, relancez gSender.");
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
        if e.alarme.as_deref().is_some_and(|a| a != "Homing") && e.home_en_cours.is_none() {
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
        }
    }

    pub(super) fn entete(&mut self, t: &mut Toile, titre: &str) {
        t.aplat(PLEIN, FOND, 0);
        t.titre(24.0, 26.0, titre, 34.0, ENCRE);
        if t.bouton("Retour", r(652.0, 20.0, 124.0, 56.0), "Retour", BARRE, true) {
            self.page = Page::Accueil;
        }
    }

    // ---------- accueil ----------

    fn vue_accueil(&mut self, t: &mut Toile, f: &mut Frame, e: &Etat) {
        t.aplat(PLEIN, FOND, 0);
        super::essai::titre("Accueil");
        t.ligne(24.0, 44.0, GAUCHE, &heure(), P::Etroit, 50.0, ENCRE, 200.0);
        let (etat, c) = match () {
            _ if e.deplace() || e.mach == Machine::Run => ("La machine bouge", BLEU),
            _ if !e.home => ("Home à faire", Color32::from_rgb(0x8A, 0x5A, 0x00)),
            _ if e.fait >= 6 => ("Prête à usiner", VERT),
            _ => ("Prête", VERT),
        };
        t.forme(Shape::circle_filled(pos2(150.0, 45.0), 8.0, c));
        t.ligne(168.0, 45.0, GAUCHE, etat, P::Gras, 24.0, ENCRE, 240.0);
        // le nom du fichier est aussi le bouton qui permet d'en changer
        let q = r(440.0, 14.0, 336.0, 58.0);
        let (oui, tenu) = t.touche("Fichiers", q, true);
        t.aplat(q, if tenu { ETEINT } else { BLANC }, 11);
        icone(t, Icone::Dossier, pos2(470.0, 43.0), BLEU);
        t.ligne(500.0, 43.0, GAUCHE, e.fichier.as_deref().unwrap_or("Choisir un fichier"), P::Gras, 21.0, ENCRE, 264.0);
        if oui {
            self.aller(Page::Fichiers);
        }

        let q = r(24.0, 84.0, 400.0, 372.0);
        t.aplat(q, BLEU, 14);
        let image = r(24.0, 90.0, 400.0, 250.0);
        if let Some(i) = self.scene(f, &t.ui.ctx().clone(), Clip::Machine, image, e) {
            t.image(i, image);
        }
        for (i, a) in ["X", "Y", "Z"].into_iter().enumerate() {
            let y = 112.0 + 30.0 * i as f32;
            t.ligne(42.0, y, GAUCHE, a, P::Etroit, 26.0, BLEU_PALE, 30.0);
            t.ligne(118.0, y, DROITE, &fr(e.wpos[i], 1), P::Etroit, 26.0, BLANC, 80.0);
        }
        let texte = if e.fait >= 6 && e.home { "Voir et démarrer" } else if e.fait > 0 { "Continuer la préparation" } else { "Préparer l’usinage" };
        if e.deplace() {
            if t.appui("Stop", r(40.0, 348.0, 368.0, 92.0)).0 {
                self.faire(Commande::ArreterDeplacement);
            }
            t.aplat(r(40.0, 348.0, 368.0, 92.0), ROUGE_TEXTE, 11);
            t.libelle(r(40.0, 348.0, 368.0, 92.0), "Stop", None, style(ROUGE_TEXTE, BLANC, 36.0));
        } else if t.bouton("Préparer", r(40.0, 348.0, 368.0, 92.0), texte, style(BLANC, ENCRE, 30.0), true) {
            self.aller(Page::Preparer);
        }

        let libre = e.libre();
        let place = |i: usize| r(440.0 + 172.0 * (i % 2) as f32, 84.0 + 126.0 * (i / 2) as f32, 164.0, 120.0);
        let tuiles = [
            ("Déplacer", Icone::Croix, false, libre || e.deplace()),
            ("Fraise en haut", Icone::Haut, true, libre && e.home),
            ("Aller au zéro", Icone::Cible, true, libre && e.home),
            ("Téléphone", Icone::Telephone, false, true),
            ("Configurations", Icone::Fiche, false, true),
            ("Paramètres", Icone::Curseurs, false, true),
        ];
        for (i, (nom, ic, long, actif)) in tuiles.into_iter().enumerate() {
            let q = place(i);
            let s = style(if actif { BLANC } else { Color32::from_rgb(0xD5, 0xDC, 0xE3) }, ENCRE, 21.0);
            let c = if actif { BLEU } else { TRAIT };
            let oui = if long {
                t.appui_long(nom, q, s, TENIR, actif)
            } else {
                let (oui, tenu) = t.touche(nom, q, actif);
                t.aplat(q, if tenu { ETEINT } else { s.fond }, 11);
                oui
            };
            let y = q.top() + if long { 34.0 } else { 44.0 };
            icone(t, ic, pos2(q.center().x, y), c);
            t.ligne(q.center().x, y + 38.0, CENTRE, nom, P::Gras, 21.0, if actif { ENCRE } else { GRIS }, 156.0);
            if long {
                t.ligne(q.center().x, y + 63.0, CENTRE, if e.home { "Maintenir" } else { "Après le Home" }, P::Moyen, 18.0, GRIS, 156.0);
            }
            if oui {
                match i {
                    0 => self.aller(Page::Deplacer(false)),
                    1 => self.faire(Commande::FraiseEnHaut),
                    2 => self.faire(Commande::AllerAuZero),
                    3 => self.aller(Page::Telephone),
                    4 => self.aller(Page::Configs),
                    _ => self.aller(Page::Parametres),
                }
            }
        }
    }

    // ---------- préparation ----------

    fn vue_preparer(&mut self, t: &mut Toile, f: &mut Frame, e: &Etat) {
        t.aplat(PLEIN, FOND, 0);
        t.ligne(32.0, 45.0, GAUCHE, &heure(), P::Etroit, 44.0, ENCRE, 110.0);
        if t.bouton("Menu", r(144.0, 20.0, 100.0, 50.0), "Menu", style(BLANC, ENCRE, 20.0).bord(TRAIT), true) {
            self.page = Page::Accueil;
        }
        for (i, nom) in ETAPES.into_iter().enumerate() {
            let (q, fait, ici) = (r(20.0, 76.0 + 65.0 * i as f32, 224.0, 59.0), (i as u8) < e.fait, i as u8 == e.fait);
            if fait {
                let (oui, tenu) = t.touche(nom, q, i > 0 && e.libre());
                t.aplat(q, if tenu { ETEINT } else { BLANC }, 10);
                if oui {
                    self.faire(Commande::RevenirEtape(i as u8));
                }
            } else if ici {
                t.aplat(r(20.0, q.top(), 244.0, 59.0), BLEU, 10);
            }
            t.rond(46.0, q.center().y, fait, if ici { BLANC } else { TRAIT });
            t.ligne(72.0, q.center().y, GAUCHE, nom, P::Demi, 21.0, if ici { BLANC } else if fait { ENCRE } else { GRIS }, 168.0);
        }
        let q = r(260.0, 20.0, 520.0, 440.0);
        if e.fait >= 6 {
            return self.panneau_pret(t, f, e, q);
        }
        t.aplat(q, BLEU, 14);
        self.etape(t, f, e);
    }

    fn etape(&mut self, t: &mut Toile, f: &mut Frame, e: &Etat) {
        let libre = e.libre();
        let peut_home = libre || (e.mach == Machine::Alarm && !e.usine());
        let (titre, clip, aide) = match e.fait {
            0 => ("Faire le Home", Clip::Home, "Dégagez la machine. Le Z monte, puis X et Y vont en butée."),
            1 => ("Brider la pièce", Clip::Piece, "Poussez la pièce contre la butée, puis serrez les brides."),
            2 => ("Zéro X et Y", Clip::Zero, "Pièce contre la butée\u{a0}? Gardez le zéro en mémoire. Sinon, réglez un autre coin."),
            3 => ("Monter la fraise", Clip::Fraise, "Serrez la fraise, puis amenez-la 5 à 10 mm au-dessus de la pièce."),
            4 if e.essai_contact < 2 && e.contact => ("Tester le contact", Clip::Contact, "Contact vu\u{a0}! Écartez maintenant la cale de la fraise."),
            4 if e.essai_contact < 2 => ("Tester le contact", Clip::Contact, "Mettez la pince sur la fraise, puis touchez la fraise avec la cale."),
            4 if e.contact => ("Palper le Z", Clip::Palper, "La cale touche déjà la fraise. Écartez-les."),
            4 => ("Palper le Z", Clip::Palper, "Contact vérifié. Posez la cale sur la pièce, juste sous la fraise."),
            _ => ("Tout retirer", Clip::Retirer, "Enlevez la pince et la cale. Rien ne doit rester sur la pièce."),
        };
        t.titre(280.0, 34.0, titre, 36.0, BLANC);
        if e.arret && e.fait == 0 {
            t.ligne(760.0, 56.0, DROITE, "La machine a été arrêtée.", P::Demi, 20.0, Color32::from_rgb(0xFF, 0xD8, 0x8A), 230.0);
        }
        let image = r(280.0, 86.0, 240.0, 232.0);
        if let Some(i) = self.scene(f, &t.ui.ctx().clone(), clip, image, e) {
            if clip == Clip::Home { t.image(i, image) } else { t.vignette(i, image, Color32::from_rgb(0x2E, 0x68, 0xA8)) }
        }
        let h = t.hauteur(224.0, aide, P::Demi, 24.0, 31.0);
        t.texte(536.0, 204.0 - h / 2.0, 228.0, aide, P::Demi, 24.0, 31.0, BLANC);

        let (seul, un, deux) = (r(280.0, 332.0, 480.0, 108.0), r(280.0, 332.0, 233.0, 108.0), r(527.0, 332.0, 233.0, 108.0));
        let suivant = |app: &App| app.faire(Commande::EtapeSuivante);
        match e.fait {
            0 => {
                if t.tenir("Lancer le Home", seul, "Lancer le Home", "Maintenir appuyé", eteint(SUR_BLEU, peut_home), TENIR, peut_home) {
                    self.faire(Commande::Home);
                }
            }
            2 => {
                if t.bouton("Régler", un, "Régler", CONTOUR, true) {
                    self.aller(Page::Deplacer(true));
                }
                if t.bouton("Garder", deux, "Garder", SUR_BLEU, true) {
                    suivant(self);
                }
            }
            3 => {
                if t.bouton("Déplacer", un, "Déplacer", CONTOUR, true) {
                    self.aller(Page::Deplacer(false));
                }
                if t.bouton("C’est fait", deux, "C’est fait", SUR_BLEU, true) {
                    suivant(self);
                }
            }
            4 if e.essai_contact < 2 => {
                t.aplat(seul, if e.contact { JAUNE } else { BLEU_NUIT }, 11);
                t.libelle(seul, if e.contact { "Contact vu" } else { "En attente du contact" }, None, style(BLEU, if e.contact { ENCRE } else { BLANC }, 28.0));
            }
            4 => {
                if t.bouton("Déplacer", un, "Déplacer", CONTOUR, true) {
                    self.aller(Page::Deplacer(false));
                }
                let actif = libre && !e.contact;
                if t.tenir("Palper", deux, "Palper", "Maintenir appuyé", eteint(SUR_BLEU, actif), TENIR, actif) {
                    self.faire(Commande::Palper);
                }
            }
            _ => {
                if t.bouton("C’est fait", seul, "C’est fait", SUR_BLEU, true) {
                    suivant(self);
                }
            }
        }
    }

    fn panneau_pret(&mut self, t: &mut Toile, f: &mut Frame, e: &Etat, q: Rect) {
        let non = e.empechement();
        let (fond, encre) = if non.is_some() { (BLANC, ENCRE) } else { (VERT, BLANC) };
        t.aplat(q, fond, 14);
        let bouge = e.deplace();
        let contour = e.trajet && e.contour;
        t.titre(280.0, 34.0, if contour { "Contour en cours" } else { non.unwrap_or("Tout est prêt") }, 36.0, encre);
        let doux = if non.is_some() { GRIS } else { Color32::from_rgb(0xB5, 0xDD, 0xD2) };
        let mut lignes = vec![];
        if let Some(n) = &e.fichier {
            lignes.push(("Fichier", n.clone()));
            if e.job.estime > 0.0 {
                lignes.push(("Durée", format!("Environ {} min", (e.job.estime / 60.0).round().max(1.0))));
            }
            lignes.push(("Profondeur", e.profondeur().0));
        } else {
            lignes.push(("Fichier", "Chargez un fichier dans gSender.".into()));
        }
        let dessin = r(540.0, 84.0, 224.0, 224.0);
        t.aplat(dessin, if non.is_some() { BLEU } else { VERT_NUIT }, 11);
        self.dessiner_trajet(t, f, e, dessin, 1.0, contour);
        let mut y = 86.0;
        for (a, b) in lignes {
            t.ligne(280.0, y, HAUT, a, P::Moyen, 19.0, doux, 240.0);
            let b: String = if b.chars().count() > 58 { b.chars().take(57).chain(['…']).collect() } else { b };
            y += 23.0 + t.texte(280.0, y + 23.0, 248.0, &b, P::Gras, 22.0, 27.0, encre) + 8.0;
        }
        if bouge {
            if t.bouton("Stop", r(280.0, 332.0, 480.0, 108.0), "Stop", style(ROUGE_TEXTE, BLANC, 40.0), true) {
                self.faire(Commande::ArreterDeplacement);
            }
            return;
        }
        // le tour de la zone, fraise en haut, pour voir si tout tient sur la pièce
        let jauge = Color32::from_rgb(0x8F, 0xD9, 0xC3);
        let s = match (e.peut_contour(), non.is_some()) {
            (false, _) => style(ETEINT, GRIS, 26.0),
            (_, true) => style(BLEU, BLANC, 26.0),
            _ => Style { taille: 26.0, ..CONTOUR },
        };
        if t.tenir("Contour", r(280.0, 332.0, 233.0, 108.0), "Voir le contour", "Maintenir appuyé", s, TENIR, e.peut_contour()) {
            self.faire(Commande::Contour);
        }
        let s = if non.is_some() { style(ETEINT, GRIS, 32.0) } else { SUR_BLEU.jauge(jauge) };
        if t.tenir("Démarrer", r(527.0, 332.0, 233.0, 108.0), "Démarrer", "Maintenir appuyé", s, TENIR, non.is_none()) {
            self.faire(Commande::Demarrer);
        }
    }

    fn dessiner_trajet(&mut self, t: &Toile, f: &mut Frame, e: &Etat, q: Rect, avance: f32, fraise: bool) {
        self.dessiner_contenu(t, f, &e.contenu, q, avance, fraise.then(|| e.wpos.map(|v| v as f32)));
    }
    fn dessiner_contenu(&mut self, t: &Toile, f: &mut Frame, c: &Arc<Fichier>, q: Rect, avance: f32, p: Option<[f32; 3]>) {
        let ppp = t.ui.ctx().pixels_per_point();
        let taille = [(q.width() * ppp).round() as i32, (q.height() * ppp).round() as i32];
        if let Some(i) = self.atelier.as_mut().and_then(|a| a.trajet(c, avance, p, taille, f)) {
            t.image(i, q);
        }
    }

    // ---------- déplacement ----------

    fn vue_deplacer(&mut self, t: &mut Toile, e: &Etat, zero: bool) {
        t.aplat(PLEIN, FOND, 0);
        let bouge = e.deplace();
        t.titre(24.0, 34.0, if zero { "Aller au coin de la pièce" } else { "Déplacer la fraise" }, 32.0, ENCRE);
        if bouge {
            if t.bouton("Stop", r(592.0, 20.0, 184.0, 64.0), "Stop", style(ROUGE_TEXTE, BLANC, 28.0), true) {
                self.faire(Commande::ArreterDeplacement);
            }
        } else {
            if zero && t.tenir_court("Zéro ici", r(480.0, 20.0, 148.0, 64.0), style(VERT, BLANC, 22.0).jauge(VERT_NUIT), e.libre()) {
                self.faire(Commande::ZeroXY);
                self.page = Page::Preparer;
            }
            if t.bouton("Terminé", r(640.0, 20.0, 136.0, 64.0), if zero { "Annuler" } else { "Terminé" }, BARRE, true) {
                self.page = self.retour;
            }
        }
        if let Some([x, y]) = self.roue(t, pos2(204.0, 276.0), bouge) {
            self.faire(Commande::Deplacer([x * self.pas, y * self.pas, 0.0]));
        }
        for (id, sens, y) in [("monter", 1.0, 92.0), ("descendre", -1.0, 280.0)] {
            let q = r(400.0, y, 98.0, 180.0);
            let (appui, tenu) = t.appui(id, q);
            t.aplat(q, if tenu { BLEU_NUIT } else { BLEU }, 16);
            let (m, k) = (q.center(), sens as f32);
            fleche(t, m - vec2(0.0, 46.0 * k), vec2(0.0, -k), 15.0, BLANC);
            t.ligne(m.x, m.y + 4.0 * k, CENTRE, if sens > 0.0 { "Z +" } else { "Z \u{2212}" }, P::Gras, 32.0, BLANC, 80.0);
            t.ligne(m.x, m.y + 44.0 * k, CENTRE, id, P::Demi, 18.0, BLANC, 84.0);
            if appui {
                self.faire(Commande::Deplacer([0.0, 0.0, sens * self.pas]));
            }
        }
        t.ligne(512.0, 108.0, GAUCHE, "Distance par appui, en mm", P::Moyen, 20.0, GRIS, 264.0);
        for (i, v) in [0.1, 1.0, 10.0].into_iter().enumerate() {
            let choisi = self.pas == v;
            let s = if choisi { style(ENCRE, BLANC, 28.0) } else { style(BLANC, ENCRE, 28.0).bord(ENCRE) };
            let nom = v.to_string().replace('.', ",");
            if t.bouton(&format!("pas {nom}"), r(512.0 + 91.0 * i as f32, 130.0, 82.0, 72.0), &nom, s, true) {
                self.pas = v;
            }
        }
        for (i, a) in ["X", "Y", "Z"].into_iter().enumerate() {
            let y = 236.0 + 47.0 * i as f32;
            t.ligne(512.0, y, GAUCHE, a, P::Etroit, 44.0, GRIS, 60.0);
            t.ligne(776.0, y, DROITE, &fr(e.wpos[i], 1), P::Etroit, 44.0, ENCRE, 220.0);
        }
        // pour vérifier le zéro de la pièce : la fraise monte, puis X et Y y vont
        let actif = e.libre() && e.home;
        let s = if actif { style(BLEU, BLANC, 25.0) } else { style(ETEINT, GRIS, 25.0) };
        if t.tenir("Zéro X Y", r(512.0, 366.0, 264.0, 94.0), "Aller au zéro X Y", if e.home { "Maintenir appuyé" } else { "Après le Home" }, s, TENIR, actif) {
            self.faire(Commande::AllerAuZero);
        }
    }
    /// La roue de déplacement : 8 directions autour du pas choisi. Rend la direction dès l'appui, une seule fois.
    /// Pendant un mouvement, le centre devient un bouton Stop.
    fn roue(&mut self, t: &mut Toile, m: Pos2, bouge: bool) -> Option<[f64; 2]> {
        const BORD: f32 = 184.0;
        const DEHORS: f32 = 167.0;
        const DEDANS: f32 = 66.0;
        t.forme(Shape::circle_filled(m, BORD, ENCRE));
        // graduée comme la manivelle d'une machine
        for i in 0..72 {
            let u = eframe::egui::Vec2::angled(i as f32 * 5f32.to_radians());
            let l = if i % 9 == 0 { 10.0 } else { 5.0 };
            t.forme(Shape::line_segment([m + u * (BORD - 3.5), m + u * (BORD - 3.5 - l)], Stroke::new(1.6, TRAIT)));
        }
        let quart = std::f32::consts::FRAC_PI_4;
        let (parti, tenu) = t.appui_ou("roue", Rect::from_center_size(m, vec2(2.0 * BORD, 2.0 * BORD)));
        // le secteur du doigt, compté depuis X + dans le sens de l'horloge
        let secteur = |p: Pos2| {
            let v = p - m;
            (DEDANS - 4.0..=BORD).contains(&v.length()).then(|| (v.angle() / quart).round().rem_euclid(8.0) as usize)
        };
        let (parti, tenu) = (parti.and_then(secteur), tenu.and_then(secteur));
        const NOMS: [(&str, [f64; 2]); 8] = [
            ("X +", [1.0, 0.0]),
            ("X + Y \u{2212}", [1.0, -1.0]),
            ("Y \u{2212}", [0.0, -1.0]),
            ("X \u{2212} Y \u{2212}", [-1.0, -1.0]),
            ("X \u{2212}", [-1.0, 0.0]),
            ("X \u{2212} Y +", [-1.0, 1.0]),
            ("Y +", [0.0, 1.0]),
            ("X + Y +", [1.0, 1.0]),
        ];
        for (i, (nom, _)) in NOMS.iter().enumerate() {
            let u = eframe::egui::Vec2::angled(quart * i as f32);
            let droit = i % 2 == 0;
            let fond = match (tenu == Some(i), droit) {
                (true, _) => BLEU_PALE,
                (_, true) => BLEU,
                _ => Color32::from_rgb(0x33, 0x46, 0x5A),
            };
            let encre = if tenu == Some(i) { ENCRE } else { BLANC };
            part(t, m, quart * i as f32, quart / 2.0, DEDANS, DEHORS, fond);
            super::essai::bouton(nom, Rect::from_center_size(m + u * 116.0 + t.o, vec2(8.0, 8.0)), true);
            if droit {
                fleche(t, m + u * 149.0, u, 11.0, encre);
                t.ligne((m + u * 111.0).x, (m + u * 111.0).y, CENTRE, nom, P::Gras, 31.0, encre, 80.0);
            } else {
                t.forme(Shape::line_segment([m + u * 90.0, m + u * 128.0], Stroke::new(6.0, encre)));
                fleche(t, m + u * 130.0, u, 17.0, encre);
            }
        }
        if bouge {
            let q = Rect::from_center_size(m, vec2(84.0, 84.0));
            let (stop, tenu) = t.appui("Stop au centre", q);
            t.forme(Shape::circle_filled(m, 58.0, if tenu { ROUGE } else { ROUGE_TEXTE }));
            t.ligne(m.x, m.y, CENTRE, "Stop", P::Gras, 32.0, BLANC, 100.0);
            if stop {
                self.faire(Commande::ArreterDeplacement);
            }
        } else {
            t.forme(Shape::circle_filled(m, 58.0, BLANC));
            t.ligne(m.x, m.y - 8.0, CENTRE, &self.pas.to_string().replace('.', ","), P::EtroitGras, 58.0, ENCRE, 100.0);
            t.ligne(m.x, m.y + 31.0, CENTRE, "mm", P::Demi, 20.0, GRIS, 100.0);
        }
        parti.map(|i| NOMS[i].1)
    }

    // ---------- pendant un mouvement ----------

    fn vue_travail(&mut self, t: &mut Toile, f: &mut Frame, e: &Etat) {
        let pause = e.flux == Flux::Paused;
        let (fond, encre, creux) = if pause { (JAUNE, ENCRE, Color32::from_rgb(0xB8, 0x7F, 0x00)) } else { (VERT, BLANC, VERT_NUIT) };
        t.aplat(PLEIN, fond, 0);
        let titre = if e.stop_en_cours { "Arrêt en cours" } else if pause { "En pause" } else { "Usinage en cours" };
        t.titre(24.0, 20.0, titre, 36.0, encre);
        t.ligne(524.0, 44.0, DROITE, &e.job.nom, P::Moyen, 21.0, encre, 215.0);
        let p = e.pourcent();
        let l = t.ligne(20.0, 158.0, GAUCHE, &p.to_string(), P::EtroitGras, 190.0, encre, 260.0);
        t.ligne(26.0 + l, 186.0, GAUCHE, "%", P::EtroitGras, 76.0, encre, 80.0);
        t.ligne(24.0, 256.0, GAUCHE, "Encore", P::Moyen, 23.0, encre, 100.0);
        t.ligne(104.0, 254.0, GAUCHE, &e.reste(), P::EtroitGras, 46.0, encre, 160.0);
        let dessin = r(284.0, 78.0, 240.0, 210.0);
        if !e.contenu.trajet.is_empty() {
            t.aplat(dessin, if pause { ENCRE } else { VERT_NUIT }, 12);
            let avance = if e.job.total > 0.0 { (e.job.recu / e.job.total) as f32 } else { 0.0 };
            self.dessiner_trajet(t, f, e, dessin.shrink(6.0), avance, true);
        }
        t.aplat(r(24.0, 304.0, 500.0, 20.0), creux, 4);
        t.aplat(r(24.0, 304.0, 5.0 * p as f32, 20.0), encre, 4);
        if pause {
            let broche = "La broche peut encore tourner. N’approchez pas les mains de la fraise.";
            let n = match &e.job.pause_erreur {
                Some(x) => format!("gSender a mis en pause : {x}."),
                None if e.job.pause_m6 => "Le fichier demande une autre fraise. Continuez dans gSender.".into(),
                None if e.job.pause_fichier => format!("Pause demandée par le fichier. {broche}"),
                None => broche.into(),
            };
            t.texte(24.0, 346.0, 500.0, &n, P::Gras, 24.0, 31.0, encre);
        } else {
            for (i, a) in ["X", "Y", "Z"].into_iter().enumerate() {
                let x = 24.0 + 172.0 * i as f32;
                t.ligne(x, 416.0, GAUCHE, a, P::Demi, 26.0, Color32::from_rgb(0xB5, 0xDD, 0xD2), 40.0);
                t.ligne(x + 26.0, 412.0, GAUCHE, &fr(e.wpos[i], 1), P::Etroit, 50.0, encre, 140.0);
            }
        }
        let m6 = pause && e.job.pause_m6;
        let (haut, plein) = (r(548.0, 20.0, 228.0, 284.0), r(548.0, 20.0, 228.0, 440.0));
        let bas = if e.stop_en_cours || m6 { plein } else { r(548.0, 320.0, 228.0, 140.0) };
        if !e.stop_en_cours {
            if pause && !m6 {
                if t.tenir("Reprendre", haut, "Reprendre", "Maintenir appuyé", REPRENDRE, TENIR, true) {
                    self.faire(Commande::Reprendre);
                }
            } else if !pause && t.bouton("Pause", haut, "Pause", style(JAUNE, ENCRE, 44.0), true) {
                self.faire(Commande::Pause);
            }
        }
        if t.tenir("Arrêter", bas, "Arrêter", "Maintenir appuyé", ARRETER, TENIR, !e.stop_en_cours) {
            self.faire(Commande::Arreter);
        }
    }

    fn vue_mouvement(&mut self, t: &mut Toile, f: &mut Frame, e: &Etat) {
        let home = e.home_en_cours.is_some();
        t.aplat(PLEIN, VERT, 0);
        super::essai::titre(if home { "Home en cours" } else { "Palpage en cours" });
        t.ligne(24.0, 62.0, GAUCHE, if home { "Home en cours" } else { "Palpage en cours" }, P::EtroitGras, 74.0, BLANC, 500.0);
        let image = r(24.0, 122.0, 282.0, 334.0);
        if let Some(i) = self.scene(f, &t.ui.ctx().clone(), if home { Clip::Home } else { Clip::Palper }, image, e) {
            if home { t.image(i, image) } else { t.vignette(i, image, Color32::from_rgb(0x1B, 0x7A, 0x64)) }
        }
        let n = if home { "Le Z monte, puis la machine va en butée. Ne touchez à rien." } else { "La fraise descend doucement jusqu’à la cale. Ne touchez à rien." };
        let h = t.hauteur(204.0, n, P::Demi, 26.0, 34.0);
        t.texte(322.0, 286.0 - h / 2.0, 206.0, n, P::Demi, 26.0, 34.0, BLANC);
        if t.bouton("Arrêter", r(548.0, 20.0, 228.0, 440.0), "Arrêter", style(BLANC, ROUGE_TEXTE, 40.0), true) {
            self.faire(Commande::Couper);
        }
    }

    fn vue_attente(&mut self, t: &mut Toile) {
        t.aplat(PLEIN, JAUNE, 0);
        super::essai::titre("En attente");
        t.ligne(24.0, 160.0, GAUCHE, "En attente", P::EtroitGras, 112.0, ENCRE, 500.0);
        t.texte(24.0, 236.0, 480.0, "Un mouvement est resté en pause. Terminez-le ou annulez-le.", P::Demi, 28.0, 38.0, ENCRE);
        if t.tenir("Terminer", r(548.0, 20.0, 228.0, 284.0), "Terminer", "Maintenir appuyé", REPRENDRE, TENIR, true) {
            self.faire(Commande::Continuer);
        }
        if t.tenir("Annuler", r(548.0, 320.0, 228.0, 140.0), "Annuler", "Maintenir appuyé", ARRETER, TENIR, true) {
            self.faire(Commande::Couper);
        }
    }

    fn vue_alarme(&mut self, t: &mut Toile, e: &Etat) {
        let code = e.alarme.as_deref().unwrap_or("");
        t.aplat(PLEIN, ROUGE, 0);
        super::essai::titre("Alarme");
        t.ligne(24.0, 72.0, GAUCHE, "Alarme", P::EtroitGras, 112.0, BLANC, 700.0);
        t.texte(24.0, 134.0, 750.0, alarme(code), P::Gras, 28.0, 36.0, BLANC);
        let palpage = matches!(code, "4" | "5");
        let l = [if palpage { "Vérifiez la pince, la cale et la hauteur de la fraise." } else { "Regardez ce qui a bloqué et dégagez la fraise." }, "Relâchez l’arrêt d’urgence s’il est enfoncé.", "Refaites le Home, puis le palpage."];
        for (i, x) in l.into_iter().enumerate() {
            t.ligne(24.0, 206.0 + 38.0 * i as f32, GAUCHE, &format!("{}.  {x}", i + 1), P::Demi, 24.0, BLANC, 750.0);
        }
        let qui = self.p.contact.as_ref().map_or("demandez de l’aide".into(), |c| format!("appelez {c}"));
        t.texte(24.0, 372.0, 400.0, &format!("Alarme n° {code}. En cas de doute, {qui}."), P::Moyen, 22.0, 28.0, BLANC);
        if t.tenir("Refaire le Home", r(456.0, 344.0, 320.0, 112.0), "Refaire le Home", "Maintenir appuyé", ARRETER, TENIR, true) {
            self.page = Page::Preparer;
            self.faire(Commande::Home);
        }
    }

    fn vue_fini(&mut self, t: &mut Toile, e: &Etat) {
        let Some((nom, ms)) = &e.fini else { return };
        t.aplat(PLEIN, BLEU, 0);
        super::essai::titre("Pièce terminée");
        t.ligne(24.0, 72.0, GAUCHE, "Pièce terminée", P::EtroitGras, 112.0, BLANC, 750.0);
        t.ligne(24.0, 158.0, GAUCHE, &format!("{nom}, usiné en {} min", (ms / 60000.0).round().max(1.0)), P::Gras, 28.0, BLANC, 750.0);
        t.texte(24.0, 196.0, 740.0, "Attendez que la broche soit arrêtée avant de retirer la pièce.", P::Moyen, 26.0, 34.0, BLANC);
        t.texte(24.0, 240.0, 740.0, "Pour finir la séance, touchez Disconnect dans gSender.", P::Moyen, 22.0, 30.0, BLANC);
        let vers = |app: &mut App, p: Page| {
            app.faire(Commande::PieceSuivante);
            app.page = p;
        };
        if t.bouton("Menu", r(24.0, 328.0, 240.0, 128.0), "Menu", CONTOUR, true) {
            vers(self, Page::Accueil);
        }
        if t.bouton("Autre pièce", r(280.0, 328.0, 496.0, 128.0), "Autre pièce", style(BLANC, BLEU_NUIT, 34.0), true) {
            vers(self, Page::Preparer);
        }
    }

    fn vue_absente(&mut self, t: &mut Toile, titre: &str, aide: &str) {
        t.aplat(PLEIN, ENCRE, 0);
        t.ligne(44.0, 124.0, GAUCHE, &heure(), P::Etroit, 210.0, BLANC, 700.0);
        t.titre(48.0, 236.0, titre, 32.0, BLANC);
        t.texte(48.0, 282.0, 700.0, aide, P::Moyen, 24.0, 32.0, Color32::from_rgb(0xC3, 0xCE, 0xD9));
        self.annexes(t);
    }
    fn annexes(&mut self, t: &mut Toile) {
        let s = style(SOMBRE, BLANC, 24.0);
        if t.bouton("Téléphone", r(48.0, 376.0, 340.0, 76.0), "Téléphone et tablette", s, true) {
            self.aller(Page::Telephone);
        }
        if t.bouton("Paramètres", r(404.0, 376.0, 220.0, 76.0), "Paramètres", s, true) {
            self.aller(Page::Parametres);
        }
    }

    /// Aucune CNC dans gSender : on choisit la sienne parmi ce qui est branché.
    fn vue_deconnectee(&mut self, t: &mut Toile, e: &Etat) {
        let ctx = t.ui.ctx().clone();
        if self.liste_demandee.is_none_or(|d| d.elapsed() > Duration::from_secs(3)) {
            self.liste_demandee = Some(std::time::Instant::now());
            self.faire(Commande::ListerPeripheriques);
        }
        ctx.request_repaint_after(Duration::from_secs(3));
        t.aplat(PLEIN, ENCRE, 0);
        t.titre(48.0, 34.0, "La CNC est déconnectée", 36.0, BLANC);
        t.ligne(752.0, 56.0, DROITE, &heure(), P::Etroit, 50.0, BLANC, 160.0);
        let aide = |t: &Toile, s: &str| {
            t.texte(48.0, 88.0, 700.0, s, P::Moyen, 24.0, 32.0, Color32::from_rgb(0xC3, 0xCE, 0xD9));
        };
        self.annexes(t);
        if let Some(p) = &e.connexion {
            aide(t, "gSender se connecte à la CNC…");
            let q = r(48.0, 144.0, 704.0, 104.0);
            t.aplat(q, BLEU_NUIT, 14);
            t.ligne(400.0, 196.0, CENTRE, &format!("Connexion à {}", p.rsplit('/').next().unwrap_or(p)), P::Gras, 30.0, BLANC, 660.0);
            return;
        }
        let Some(l) = &e.peripheriques else { return aide(t, "Recherche des périphériques branchés…") };
        let autres = l.iter().filter(|p| !p.cnc).count();
        if autres == 0 {
            self.autres_ports = false;
        }
        let montre: Vec<_> = l.iter().filter(|p| p.cnc != self.autres_ports).collect();
        aide(t, match (self.autres_ports, montre.len()) {
            (true, _) => "gSender ne reconnaît pas de CNC sur ces ports.",
            (_, 0) => "Aucune CNC trouvée. Allumez-la et vérifiez son câble USB. Elle apparaîtra ici toute seule.",
            (_, 1) => "Touchez le bouton pour la connecter dans gSender.",
            _ => "Touchez la vôtre pour la connecter dans gSender.",
        });
        // une seule : un grand bouton ; plusieurs : deux colonnes
        let seule = montre.len() == 1 && !self.autres_ports;
        for (i, p) in montre.into_iter().take(4).enumerate() {
            let q = if seule { r(48.0, 144.0, 704.0, 152.0) } else { r(48.0 + 360.0 * (i % 2) as f32, 144.0 + 112.0 * (i / 2) as f32, 344.0, 100.0) };
            let (oui, tenu) = t.touche(&format!("Connecter {}", p.nom()), q, true);
            let fond = if p.cnc { BLEU } else { SOMBRE };
            t.aplat(q, if tenu { BLEU_NUIT } else { fond }, 14);
            let titre = match (seule, p.cnc) {
                (true, _) => "Connecter la CNC".to_string(),
                (_, true) => format!("CNC sur {}", p.nom()),
                _ => p.nom().to_string(),
            };
            t.ligne(q.center().x, q.center().y - 15.0, CENTRE, &titre, P::Gras, if seule { 38.0 } else { 27.0 }, BLANC, q.width() - 32.0);
            let detail = if seule { format!("USB, port {}", p.nom()) } else if p.cnc { "Prise USB".into() } else { "Essayer quand même".into() };
            t.ligne(q.center().x, q.center().y + if seule { 26.0 } else { 20.0 }, CENTRE, &detail, P::Moyen, 20.0, BLANC, q.width() - 32.0);
            if oui {
                self.faire(Commande::Connecter(p.port.clone()));
            }
        }
        if autres > 0 && t.bouton("Autres ports", r(640.0, 376.0, 112.0, 76.0), if self.autres_ports { "Retour" } else { "Autres\nports" }, style(SOMBRE, BLANC, 22.0), true) {
            self.autres_ports ^= true;
        }
    }

    // ---------- veille ----------

    pub(super) fn vue_veille(&mut self, t: &mut Toile, f: &mut Frame, e: &Etat) {
        let ctx = t.ui.ctx().clone();
        super::essai::titre("Veille");
        let tout = Rect::from_min_size(Pos2::ZERO - t.o, ctx.content_rect().size());
        t.aplat(tout, Color32::BLACK, 0);
        let depuis = self.veille.map_or(Duration::ZERO, |v| v.elapsed());
        // la 3D s'arrête au bout de 20 minutes : l'horloge seule ne coûte rien
        let anime = self.p.veille_3d && depuis < Duration::from_secs(20 * 60) && self.atelier.is_some();
        let minute = Local::now().minute() as f32;
        // rien ne reste au même endroit, pour ne pas marquer l'écran
        let (dx, dy) = (14.0 * (minute * 1.7).sin(), 12.0 * (minute * 2.3).cos());
        if anime {
            let s = (depuis.as_secs_f32() * 15.0).floor() / 15.0;
            let m = [0.5 + 0.42 * (s * 0.23).sin(), 0.5 + 0.42 * (s * 0.31).cos(), 0.72 + 0.25 * (s * 0.5).sin()];
            let q = r(350.0 + dx, 20.0 + dy, 440.0, 430.0);
            let ppp = ctx.pixels_per_point();
            let taille = [(q.width() * ppp).round() as i32, (q.height() * ppp).round() as i32];
            let i = self.atelier.as_mut().unwrap().scene(f, Clip::Machine, 0.0, m, 0.5 * (s * 0.11).sin(), taille);
            t.image(i, q);
            ctx.request_repaint_after(Duration::from_millis(66));
        } else {
            ctx.request_repaint_after(Duration::from_secs(60 - Local::now().second().min(59) as u64));
        }
        let x = if anime { 34.0 } else { 150.0 + 6.0 * dx };
        t.ligne(x + dx, 200.0 + dy, GAUCHE, &heure(), P::Etroit, if anime { 160.0 } else { 230.0 }, BLANC, 600.0);
        let etat = if !e.lien { "gSender ne répond pas" } else if e.port.is_none() { "CNC déconnectée" } else { "CNC au repos" };
        t.ligne(x + dx + 4.0, (if anime { 300.0 } else { 335.0 }) + dy, GAUCHE, etat, P::Demi, 26.0, Color32::from_rgb(0x8A, 0x96, 0xA3), 400.0);
        // le premier appui réveille seulement
        if t.touche("Réveiller", tout, true).0 {
            self.veille = None;
        }
    }

    // ---------- téléphone et tablette ----------

    fn vue_telephone(&mut self, t: &mut Toile) {
        self.entete(t, "Téléphone et tablette");
        let hote = self.coeur.adresse().or_else(|| ecran_cnc_coeur::ip_locale().map(|i| format!("{i}:{}", ecran_cnc_coeur::PORT_GSENDER)));
        let camera = self.camera && self.p.camera.is_some();
        let url = if camera { self.p.camera.clone() } else { hote.map(|h| format!("http://{h}")) };
        let carte = r(24.0, 96.0, 360.0, 360.0);
        t.aplat(carte, BLANC, 14);
        let Some(url) = url else {
            t.texte(48.0, 240.0, 312.0, "Le Pi n’est pas connecté au réseau.", P::Demi, 24.0, 31.0, ENCRE);
            return;
        };
        if let Ok(qr) = qrcodegen::QrCode::encode_text(&url, qrcodegen::QrCodeEcc::Medium) {
            let n = qr.size();
            let c = (312.0 / n as f32).floor();
            let o = carte.center() - vec2(1.0, 1.0) * (c * n as f32 / 2.0);
            for y in 0..n {
                for x in (0..n).filter(|&x| qr.get_module(x, y)) {
                    t.aplat(r(o.x.round() + x as f32 * c, o.y.round() + y as f32 * c, c, c), Color32::BLACK, 0);
                }
            }
        }
        let mut y = 100.0;
        if self.p.camera.is_some() {
            for (i, (nom, v)) in [("gSender", false), ("Caméra", true)].into_iter().enumerate() {
                let s = if camera == v { style(ENCRE, BLANC, 24.0) } else { style(BLANC, ENCRE, 24.0).bord(ENCRE) };
                if t.bouton(nom, r(408.0 + 188.0 * i as f32, 96.0, 180.0, 64.0), nom, s, true) {
                    self.camera = v;
                }
            }
            y = 180.0;
        }
        for (i, l) in ["Mettez-le sur le Wi-Fi de la maison.", "Avec son appareil photo, visez le carré.", "Touchez le lien qui s’affiche."].into_iter().enumerate() {
            t.ligne(408.0, y + 1.0, HAUT, &(i + 1).to_string(), P::EtroitGras, 28.0, BLEU, 30.0);
            y += t.texte(434.0, y, 346.0, l, P::Demi, 21.0, 28.0, ENCRE) + 8.0;
        }
        t.ligne(408.0, y + 24.0, GAUCHE, url.trim_start_matches("http://"), P::EtroitGras, 34.0, BLEU, 368.0);
        if !camera {
            let q = r(408.0, 380.0, 368.0, 76.0);
            t.aplat(q, JAUNE, 11);
            t.texte(424.0, 390.0, 340.0, "gSender commande vraiment la machine. Restez à côté de la CNC.", P::Demi, 21.0, 27.0, ENCRE);
        }
    }

    // ---------- paramètres ----------

    fn vue_parametres(&mut self, t: &mut Toile, e: &Etat) {
        self.entete(t, "Paramètres");
        if t.bouton("Quitter", r(404.0, 20.0, 236.0, 56.0), "Quitter vers le bureau", style(BLANC, ENCRE, 20.0), !e.usine()) {
            if !self.confirme {
                ecran_cnc_coeur::maj::confirmer();
            }
            ecran_cnc_coeur::maj::quitter();
            self.dire("Impossible de quitter l’écran.");
        }
        let avant = self.p.clone();
        let choix = |t: &mut Toile, y: f32, nom: &str, l: &[(&str, bool)]| -> Option<usize> {
            t.ligne(24.0, y + 25.0, GAUCHE, nom, P::Demi, 23.0, ENCRE, 250.0);
            let w = (492.0 - 8.0 * (l.len() - 1) as f32) / l.len() as f32;
            let mut r_ = None;
            for (i, (n, oui)) in l.iter().enumerate() {
                let s = if *oui { style(ENCRE, BLANC, 22.0) } else { style(BLANC, ENCRE, 22.0) };
                if t.bouton(n, r(284.0 + (w + 8.0) * i as f32, y, w, 50.0), n, s, true) {
                    r_ = Some(i);
                }
            }
            r_
        };
        let p = &mut self.p;
        let d = [2, 10, 30, 0];
        if let Some(i) = choix(t, 88.0, "Mise en veille après", &[("2 min", p.veille == 2), ("10 min", p.veille == 10), ("30 min", p.veille == 30), ("Jamais", p.veille == 0)]) {
            p.veille = d[i];
        }
        if let Some(i) = choix(t, 146.0, "Écran de veille", &[("Machine 3D", p.veille_3d), ("Horloge", !p.veille_3d)]) {
            p.veille_3d = i == 0;
        }
        if let Some(i) = choix(t, 204.0, "Dessins 3D", &[("Animés", p.anime), ("Fixes", !p.anime)]) {
            p.anime = i == 0;
        }
        if let Some(i) = choix(t, 262.0, "Mises à jour", &[("Automatiques", p.maj_auto), ("À la main", !p.maj_auto)]) {
            p.maj_auto = i == 0;
        }
        if self.p != avant {
            self.garder_parametres();
        }
        t.aplat(r(24.0, 384.0, 752.0, 76.0), BLANC, 11);
        t.ligne(24.0, 345.0, GAUCHE, "Limites de la CNC", P::Demi, 23.0, ENCRE, 250.0);
        if t.bouton("Limites", r(284.0, 320.0, 492.0, 50.0), "Mesurer les courses X, Y et Z", style(BLEU, BLANC, 22.0), e.port.is_some() && !e.usine()) {
            self.page = Page::Limites;
        }
        let (texte, bouton) = match self.maj.suivi() {
            Suivi::Inconnu => ("Pas encore cherché de mise à jour.".into(), Some("Chercher")),
            Suivi::Cherche => ("Recherche en cours…".into(), None),
            Suivi::AJour => ("À jour.".into(), Some("Chercher")),
            Suivi::Disponible { version, .. } => (format!("La version {version} est disponible."), Some("Installer")),
            Suivi::Installe => ("Installation en cours…".into(), None),
            Suivi::Prete(v) => (format!("La version {v} est prête."), Some("Redémarrer l’écran")),
            Suivi::Echec(x) => (x, Some("Réessayer")),
        };
        t.ligne(44.0, 409.0, GAUCHE, &format!("Version {VERSION}"), P::Gras, 21.0, ENCRE, 460.0);
        t.ligne(44.0, 436.0, GAUCHE, &texte, P::Moyen, 20.0, GRIS, 480.0);
        if let Some(b) = bouton {
            let permis = !matches!(b, "Installer" | "Redémarrer l’écran") || !e.usine();
            if t.bouton(b, r(540.0, 394.0, 226.0, 56.0), b, style(BLEU, BLANC, 21.0), permis) {
                match b {
                    "Installer" => self.maj.installer(),
                    "Redémarrer l’écran" => std::process::exit(REDEMARRER),
                    _ => self.maj.chercher(),
                }
            }
        }
    }

    fn tableau(t: &Toile, x: f32, y: f32, l: f32, lignes: &[[String; 3]], max: usize, c: Color32, doux: Color32) -> f32 {
        let mut y = y;
        for [n, a, b] in lignes.iter().take(max) {
            t.ligne(x, y, HAUT, n, P::Moyen, 20.0, c, l - 190.0);
            t.ligne(x + l - 96.0, y, Align2::RIGHT_TOP, a, P::Moyen, 20.0, doux, 90.0);
            t.ligne(x + l, y, Align2::RIGHT_TOP, b, P::Gras, 20.0, c, 90.0);
            y += 31.0;
        }
        if lignes.len() > max {
            let n = lignes.len() - max;
            t.ligne(x, y, HAUT, &format!("et {n} autre{}", if n > 1 { "s" } else { "" }), P::Moyen, 19.0, doux, l);
            y += 25.0;
        }
        y
    }

    // ---------- fichiers du Pi ----------

    fn vue_fichiers(&mut self, t: &mut Toile, f: &mut Frame, e: &Etat) {
        const PAR_PAGE: usize = 4;
        self.entete(t, "Choisir un fichier");
        self.fichiers.suivre(self.p.dossiers_gcode(), &self.reveil);
        let choix = self.fichiers.choix();
        let liste = self.fichiers.liste();
        let vide = |t: &Toile, texte: &str| {
            t.texte(24.0, 110.0, 340.0, texte, P::Demi, 23.0, 31.0, ENCRE);
        };
        match &liste {
            None => vide(t, "Recherche des fichiers…"),
            Some(l) if l.is_empty() => vide(t, "Aucun fichier G-code sur le Raspberry Pi. Exportez-en un depuis Fusion\u{a0}: il apparaîtra ici tout seul."),
            Some(l) => {
                let pages = l.len().div_ceil(PAR_PAGE);
                self.page_fichiers = self.page_fichiers.min(pages - 1);
                for (i, x) in l.iter().skip(self.page_fichiers * PAR_PAGE).take(PAR_PAGE).enumerate() {
                    let q = r(24.0, 92.0 + 78.0 * i as f32, 356.0, 70.0);
                    let choisi = choix.as_ref().is_some_and(|c| c.0 == x.chemin);
                    let (oui, tenu) = t.touche(&format!("Fichier {}", i + 1), q, true);
                    t.aplat(q, if choisi { BLEU } else if tenu { ETEINT } else { BLANC }, 11);
                    t.ligne(40.0, q.top() + 23.0, GAUCHE, &x.nom, P::Gras, 22.0, if choisi { BLANC } else { ENCRE }, 326.0);
                    let ou = if x.dossier.is_empty() { String::new() } else { format!(", dans {}", x.dossier) };
                    t.ligne(40.0, q.top() + 49.0, GAUCHE, &format!("{}{ou}", age(x.date)), P::Moyen, 18.0, if choisi { BLANC } else { GRIS }, 326.0);
                    if oui {
                        self.fichiers.choisir(x, &self.reveil);
                    }
                }
                if pages > 1 {
                    for (nom, x, d, ok) in [("Récents", 24.0, -1isize, self.page_fichiers > 0), ("Anciens", 244.0, 1, self.page_fichiers + 1 < pages)] {
                        if t.bouton(nom, r(x, 404.0, 136.0, 52.0), nom, if ok { style(ENCRE, BLANC, 20.0) } else { style(ETEINT, GRIS, 20.0) }, ok) {
                            self.page_fichiers = (self.page_fichiers as isize + d) as usize;
                        }
                    }
                    t.ligne(202.0, 430.0, CENTRE, &format!("{} sur {pages}", self.page_fichiers + 1), P::Demi, 19.0, GRIS, 80.0);
                }
            }
        }
        t.aplat(r(396.0, 92.0, 380.0, 364.0), BLEU, 14);
        let dire = |t: &Toile, texte: &str| {
            t.texte(416.0, 116.0, 340.0, texte, P::Demi, 24.0, 32.0, BLANC);
        };
        let a = match choix {
            None => return dire(t, "Touchez un fichier pour voir son tracé."),
            Some((_, None)) => return dire(t, "Lecture du fichier…"),
            Some((_, Some(Err(x)))) => return dire(t, &x),
            Some((_, Some(Ok(a)))) => a,
        };
        t.ligne(416.0, 120.0, GAUCHE, &a.entree.nom, P::Gras, 25.0, BLANC, 340.0);
        self.dessiner_contenu(t, f, &a.contenu, r(416.0, 140.0, 340.0, 172.0), 1.0, None);
        let mm = |v: f32| fr(v as f64, 1).trim_end_matches(",0").to_string();
        let mut infos = Vec::new();
        if let Some([x, y]) = a.contenu.etendue() {
            infos.push(format!("{} × {} mm", mm(x), mm(y)));
        }
        if let Some(z) = a.contenu.zmin {
            infos.push(format!("descend à {} mm", mm((-z).max(0.0) as f32)));
        }
        t.ligne(416.0, 330.0, GAUCHE, &infos.join(", "), P::Demi, 21.0, BLANC, 340.0);
        let deja = e.empreinte == a.empreinte && e.fichier.is_some();
        let (texte, ok) = if deja { ("Déjà chargé", false) } else if !e.libre() { ("La machine bouge", false) } else { ("Charger", true) };
        if t.bouton("Charger", r(416.0, 354.0, 340.0, 84.0), texte, eteint(style(BLANC, ENCRE, 30.0), ok), ok) {
            self.faire(Commande::Charger(a));
            self.page = Page::Accueil;
        }
    }

    // ---------- configurations ----------

    fn vue_configs(&mut self, t: &mut Toile, e: &Etat) {
        let compte = |n: usize| format!("{n} changement{}", if n > 1 { "s" } else { "" });
        let der = self.configs.versions.last().cloned();
        if let Some((c, vu)) = self.configs.fige.clone() {
            t.aplat(PLEIN, JAUNE, 0);
            let l = der.as_ref().map(|d| ecarts(&d.config, &c)).unwrap_or_default();
            t.titre(24.0, 20.0, &format!("Enregistrer la version {}\u{a0}?", der.as_ref().map_or(1, |d| d.numero + 1)), 36.0, ENCRE);
            let sous = der.as_ref().map_or(format!("Première version\u{a0}: {} réglages et le zéro de la pièce.", c.reglages.len()), |d| format!("{} depuis la version {}", compte(l.len()), d.numero));
            t.ligne(24.0, 70.0, HAUT, &sous, P::Demi, 21.0, ENCRE, 750.0);
            Self::tableau(t, 24.0, 108.0, 752.0, &l, 4, ENCRE, Color32::from_rgb(0x4A, 0x36, 0x00));
            let q = r(24.0, 264.0, 752.0, 72.0);
            let (oui, _) = t.touche("J’ai vérifié", q, true);
            t.aplat(q, BLANC, 11);
            t.rond(58.0, 300.0, vu, ENCRE);
            t.ligne(86.0, 300.0, GAUCHE, "J’ai vérifié ces valeurs, la CNC marche bien avec.", P::Demi, 22.0, ENCRE, 670.0);
            if oui {
                self.configs.fige.as_mut().unwrap().1 = !vu;
            }
            if t.bouton("Annuler", r(24.0, 352.0, 220.0, 104.0), "Annuler", style(Color32::TRANSPARENT, ENCRE, 28.0).bord(ENCRE), true) {
                self.configs.fige = None;
            }
            let s = if vu { style(VERT, BLANC, 28.0).jauge(VERT_NUIT) } else { style(Color32::from_rgb(0xD9, 0xA0, 0x28), ENCRE, 28.0) };
            if t.tenir("Enregistrer 3 s", r(260.0, 352.0, 516.0, 104.0), "Enregistrer", if vu { "Maintenir 3 secondes" } else { "Cochez d’abord la ligne" }, s, 3.0, vu) {
                self.configs.fige = None;
                let r = configs::enregistrer(&configs::dossier(), &c, &Local::now().format("%Y-%m-%dT%H:%M").to_string());
                let dit = match r {
                    Ok(Resultat::Enregistree(n)) => format!("Version {n} enregistrée."),
                    Ok(Resultat::DejaLa) => "Cette configuration est déjà enregistrée.".into(),
                    Err(_) => "La configuration n’a pas été enregistrée.".into(),
                };
                if let Ok(v) = configs::versions(&configs::dossier()) {
                    self.configs.versions = v;
                }
                (self.configs.vue, self.configs.page) = (0, 0);
                self.dire(dit);
            }
            return;
        }
        self.entete(t, "Configurations");
        let act = App::config_actuelle(e);
        let modif = match (&act, &der) {
            (Some(a), Some(d)) => ecarts(&d.config, a),
            _ => vec![],
        };
        let n = self.configs.versions.len();
        let pages = n.div_ceil(3).max(1);
        let etat = if act.is_none() { "Machine occupée".into() } else if der.is_none() { "À enregistrer".into() } else if modif.is_empty() { "Enregistrée".into() } else { "Modifiée".to_string() };
        let mut lignes = vec![(0, "Actuelle".to_string(), etat)];
        lignes.extend(self.configs.versions.iter().rev().skip(self.configs.page * 3).take(3).map(|v| (v.numero, format!("Version {}", v.numero), quand(&v.date))));
        for (i, (num, a, b)) in lignes.into_iter().enumerate() {
            let q = r(24.0, 92.0 + 78.0 * i as f32, 232.0, 70.0);
            let choisi = self.configs.vue == num;
            let (oui, _) = t.touche(&a, q, true);
            t.aplat(q, if choisi { BLEU } else { BLANC }, 11);
            t.ligne(38.0, q.top() + 23.0, GAUCHE, &a, P::Gras, 22.0, if choisi { BLANC } else { ENCRE }, 210.0);
            t.ligne(38.0, q.top() + 49.0, GAUCHE, &b, P::Moyen, 18.0, if choisi { BLANC } else { GRIS }, 214.0);
            if oui {
                self.configs.vue = num;
            }
        }
        if pages > 1 {
            for (nom, x, d, ok) in [("Récentes", 24.0, -1isize, self.configs.page > 0), ("Anciennes", 144.0, 1, self.configs.page + 1 < pages)] {
                if t.bouton(nom, r(x, 404.0, 112.0, 52.0), nom, if ok { style(ENCRE, BLANC, 19.0) } else { style(ETEINT, GRIS, 19.0) }, ok) {
                    self.configs.page = (self.configs.page as isize + d) as usize;
                }
            }
        }
        t.aplat(r(272.0, 92.0, 504.0, 364.0), BLEU, 14);
        let doux = Color32::from_rgb(0xC5, 0xD8, 0xEC);
        let (x, l) = (292.0, 464.0);
        if let Some(v) = self.configs.versions.iter().find(|v| v.numero == self.configs.vue) {
            t.ligne(x, 124.0, GAUCHE, &format!("Version {}", v.numero), P::Gras, 30.0, BLANC, l);
            let d = act.as_ref().map(|a| ecarts(a, &v.config));
            let s = match &d {
                None => "La machine doit être au repos pour comparer.",
                Some(d) if d.is_empty() => "Identique à la config actuelle",
                _ => "La remettre changerait\u{a0}:",
            };
            t.ligne(x, 158.0, GAUCHE, s, P::Demi, 21.0, BLANC, l);
            let d = d.unwrap_or_default();
            Self::tableau(t, x, 180.0, l, &d, 4, BLANC, doux);
            let zero = if d.iter().any(|x| x[0].starts_with("Zéro")) { " Le zéro de la pièce, lui, se refait à la main." } else { "" };
            let aide = format!("Pour la remettre, dans gSender\u{a0}: Config, Import, puis le fichier {} du dossier configurations-cnc.{zero}", v.fichier);
            let h = t.hauteur(l, &aide, P::Moyen, 19.0, 25.0);
            t.texte(x, 444.0 - h, l, &aide, P::Moyen, 19.0, 25.0, BLANC);
        } else {
            t.ligne(x, 124.0, GAUCHE, "Config actuelle", P::Gras, 30.0, BLANC, l);
            let s = match (&act, &der) {
                (None, _) => "La machine doit être au repos.".into(),
                (_, None) => "Pas encore enregistrée.".into(),
                (_, Some(d)) if modif.is_empty() => format!("Identique à la version {}", d.numero),
                (_, Some(d)) => format!("{} depuis la version {}", compte(modif.len()), d.numero),
            };
            t.ligne(x, 158.0, GAUCHE, &s, P::Demi, 21.0, BLANC, l);
            Self::tableau(t, x, 182.0, l, &modif, 4, BLANC, doux);
            let ok = act.is_some() && (der.is_none() || !modif.is_empty());
            if t.bouton("Enregistrer", r(x, 354.0, l, 84.0), "Enregistrer", eteint(style(BLANC, ENCRE, 30.0), ok), ok) {
                self.configs.fige = act.map(|a| (a, false));
                self.faire(Commande::EffacerAvis);
            }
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
