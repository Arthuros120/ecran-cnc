//! Les écrans qui mesurent les courses X, Y et Z.

use super::base::*;
use super::vues::{BARRE, GAUCHE, SUR_BLEU};
use super::{App, Page, CENTRE};
use ecran_cnc_coeur::calibrage::{Calibrage, Etape, AXES};
use ecran_cnc_coeur::etat::{fr, Etat, Machine};
use ecran_cnc_coeur::Commande;
use eframe::egui::{pos2, Color32, Pos2};

const BOUT: [&str; 3] = ["à droite", "à l’avant", "en bas"];
const PLEIN: eframe::egui::Rect = eframe::egui::Rect { min: Pos2::ZERO, max: pos2(800.0, 480.0) };

impl App {
    /// Le choix de l'axe et de la méthode.
    pub(super) fn vue_limites(&mut self, t: &mut Toile, e: &Etat) {
        self.entete(t, "Limites de la machine");
        let pret = e.libre() && e.home;
        for (i, axe) in AXES.into_iter().enumerate() {
            let y = 92.0 + 86.0 * i as f32;
            t.aplat(r(24.0, y, 752.0, 78.0), BLANC, 11);
            t.ligne(44.0, y + 39.0, GAUCHE, axe, P::EtroitGras, 48.0, BLEU, 40.0);
            let v = e.reglages.as_ref().and_then(|r| r.get(&(130 + i as u32))?.parse::<f64>().ok());
            t.ligne(
                96.0,
                y + 39.0,
                GAUCHE,
                &v.map_or("…".into(), |v| format!("{} mm", fr(v, 1))),
                P::Gras,
                28.0,
                ENCRE,
                190.0,
            );
            for (nom, x, oeil) in [("Avec le capteur", 296.0, false), ("À la main", 538.0, true)] {
                let s = if !pret {
                    style(ETEINT, GRIS, 22.0)
                } else if oeil {
                    style(BLANC, ENCRE, 22.0).bord(ENCRE)
                } else {
                    style(BLEU, BLANC, 22.0)
                };
                if t.bouton(&format!("{axe} {nom}"), r(x, y + 9.0, 226.0, 60.0), nom, s, pret) {
                    self.faire(Commande::Calibrer { axe: i, a_l_oeil: oeil });
                }
            }
        }
        let marge = fr(e.mesures.marge_limites, 1).trim_end_matches(",0").to_string();
        let aide = if !e.home {
            "Faites d’abord le Home.".to_string()
        } else {
            format!("La limite dit jusqu’où l’axe peut aller. L’écran mène l’axe au bout, mesure, puis garde {marge} mm de marge. Rien n’est enregistré sans votre accord.")
        };
        t.texte(24.0, 362.0, 560.0, &aide, P::Demi, 21.0, 28.0, ENCRE);
        if !e.home
            && t.bouton("Préparer", r(600.0, 366.0, 176.0, 84.0), "Faire le Home", style(BLEU, BLANC, 22.0), true)
        {
            self.aller(Page::Preparer);
        }
    }

    pub(super) fn vue_calibrage(&mut self, t: &mut Toile, e: &Etat, c: &Calibrage) {
        let axe = AXES[c.axe];
        let mouvement = matches!(c.etape, Etape::Mesure | Etape::Oeil | Etape::Retour);
        let (fond, encre) = match c.etape {
            Etape::Essai | Etape::Pret => (BLEU, BLANC),
            Etape::Mesure | Etape::Retour => (VERT, BLANC),
            Etape::Oeil => (FOND, ENCRE),
            Etape::Resultat => (JAUNE, ENCRE),
        };
        t.aplat(PLEIN, fond, 0);
        let titre = match c.etape {
            Etape::Essai => format!("Tester le capteur {axe}"),
            Etape::Pret => format!("Mesurer l’axe {axe}"),
            Etape::Mesure => format!("Mesure de l’axe {axe}"),
            Etape::Oeil => format!("Amener {axe} au bout"),
            Etape::Retour => "Retour au Home".into(),
            Etape::Resultat => format!("Enregistrer la limite {axe}\u{a0}?"),
        };
        t.titre(24.0, 26.0, &titre, 36.0, encre);
        if !mouvement {
            let s = if fond == BLEU { style(BLEU_NUIT, BLANC, 22.0) } else { BARRE };
            if t.bouton("Annuler", r(640.0, 20.0, 136.0, 60.0), "Annuler", s, true) {
                self.faire(Commande::AbandonnerCalibrage);
            }
        }
        match c.etape {
            Etape::Essai => {
                self.rail(t, e, c, pos2(610.0, 260.0));
                let n = format!("La machine ne bouge pas. Avec le doigt, appuyez sur le capteur {axe} qui est {}, à l’opposé du Home, puis relâchez.", BOUT[c.axe]);
                t.texte(24.0, 100.0, 400.0, &n, P::Demi, 26.0, 35.0, BLANC);
                let (txt, f, x) = match (c.capteur, e.capteurs[c.axe]) {
                    (_, true) if c.capteur >= 2 => ("Vu\u{a0}! Relâchez", JAUNE, ENCRE),
                    (0, true) => ("Déjà enfoncé\u{a0}: écartez l’axe", ROUGE_PALE, ROUGE_TEXTE),
                    (3, _) => ("Capteur bon", BLANC, ENCRE),
                    _ => ("En attente du capteur", BLEU_NUIT, BLANC),
                };
                t.aplat(r(24.0, 288.0, 400.0, 72.0), f, 11);
                t.libelle(r(24.0, 288.0, 400.0, 72.0), txt, None, style(f, x, 25.0));
                t.texte(24.0, 380.0, 400.0, "Pas de réaction\u{a0}? N’utilisez pas ce capteur\u{a0}: annulez, et choisissez «\u{a0}À la main\u{a0}».", P::Moyen, 20.0, 27.0, BLANC);
            }
            Etape::Pret => {
                let l = match (c.axe, c.a_l_oeil) {
                    (2, _) => ["Retirez la fraise, la pièce et les brides.", "La broche va descendre tout en bas."],
                    (_, false) => [
                        "Rien ne doit gêner, d’un bout à l’autre de l’axe.",
                        "La broche monte, puis l’axe avance jusqu’au capteur.",
                    ],
                    (_, true) => [
                        "Rien ne doit gêner, d’un bout à l’autre de l’axe.",
                        "La broche monte, puis l’axe s’arrête 10 mm avant la limite.",
                    ],
                };
                for (i, x) in l.into_iter().enumerate() {
                    t.ligne(24.0, 122.0 + 42.0 * i as f32, GAUCHE, x, P::Demi, 25.0, BLANC, 750.0);
                }
                let suite = if c.a_l_oeil {
                    "Ensuite, vous avancez à la main, 1 mm à la fois."
                } else {
                    "Si ça force ou si ça bruite, touchez Stop."
                };
                t.ligne(24.0, 206.0, GAUCHE, suite, P::Demi, 25.0, BLANC, 750.0);
                self.coche(
                    t,
                    c,
                    256.0,
                    if c.axe == 2 {
                        "C’est vide sous la broche, et la fraise est retirée."
                    } else {
                        "J’ai vérifié\u{a0}: rien ne gêne."
                    },
                );
                let actif = c.verifie && e.libre() && e.home;
                let s = if actif { SUR_BLEU } else { style(Color32::from_rgb(0x5C, 0x82, 0xAC), BLANC, 32.0) };
                if t.tenir(
                    "Mesurer",
                    r(24.0, 352.0, 752.0, 104.0),
                    "Mesurer",
                    if c.verifie { "Maintenir appuyé" } else { "Cochez d’abord la ligne" },
                    s,
                    TENIR,
                    actif,
                ) {
                    self.faire(Commande::Mesurer);
                }
            }
            Etape::Mesure | Etape::Retour => {
                self.rail(t, e, c, pos2(400.0, 250.0));
                let n = if c.etape == Etape::Mesure {
                    if c.a_l_oeil {
                        "L’axe s’approche du bout, puis s’arrête avant."
                    } else {
                        "L’axe va jusqu’au capteur. Près du bout, il avance mm par mm."
                    }
                } else {
                    "Le bout est trouvé. L’axe recule, puis la machine refait son Home."
                };
                t.texte(24.0, 106.0, 250.0, n, P::Demi, 24.0, 32.0, BLANC);
                self.cote(t, e, c, 24.0, 400.0, BLANC);
                self.stop(t, e);
            }
            Etape::Oeil => {
                self.stop(t, e);
                t.texte(
                    24.0,
                    88.0,
                    500.0,
                    "Regardez l’axe. Avancez jusqu’à ce qu’il touche presque le bout, sans forcer.",
                    P::Demi,
                    23.0,
                    30.0,
                    ENCRE,
                );
                self.cote(t, e, c, 24.0, 196.0, ENCRE);
                for (i, v) in [0.1, 1.0, 10.0].into_iter().enumerate() {
                    let s =
                        if self.pas == v { style(ENCRE, BLANC, 26.0) } else { style(BLANC, ENCRE, 26.0).bord(ENCRE) };
                    let nom = v.to_string().replace('.', ",");
                    if t.bouton(&format!("pas {nom}"), r(262.0 + 88.0 * i as f32, 160.0, 80.0, 66.0), &nom, s, true) {
                        self.pas = v;
                    }
                }
                for (nom, x, k) in [("Reculer", 24.0, -1.0), ("Avancer", 278.0, 1.0)] {
                    if t.bouton(
                        nom,
                        r(x, 246.0, 240.0, 96.0),
                        nom,
                        if k > 0.0 { style(BLEU, BLANC, 30.0) } else { style(BLANC, ENCRE, 30.0).bord(ENCRE) },
                        e.mach == Machine::Idle,
                    ) {
                        self.faire(Commande::AvancerALOeil(self.pas * k));
                    }
                }
                let ok = e.mach == Machine::Idle;
                if t.tenir(
                    "C’est le bout",
                    r(24.0, 360.0, 494.0, 96.0),
                    "C’est le bout",
                    "Maintenir appuyé",
                    if ok { style(VERT, BLANC, 30.0).jauge(VERT_NUIT) } else { style(ETEINT, GRIS, 30.0) },
                    TENIR,
                    ok,
                ) {
                    self.faire(Commande::AuBout);
                }
            }
            Etape::Resultat => {
                for (i, (a, b)) in [("Course mesurée", c.mesure), ("Limite actuelle", c.ancien)].into_iter().enumerate()
                {
                    let y = 122.0 + 60.0 * i as f32;
                    t.ligne(24.0, y, GAUCHE, a, P::Demi, 24.0, ENCRE, 230.0);
                    t.ligne(232.0, y, GAUCHE, &format!("{} mm", fr(b, 1)), P::Gras, 32.0, ENCRE, 170.0);
                }
                let q = r(410.0, 96.0, 366.0, 116.0);
                t.aplat(q, BLANC, 14);
                t.ligne(q.center().x, 116.0, CENTRE, "Nouvelle limite, en mm", P::Demi, 20.0, GRIS, 340.0);
                t.ligne(q.center().x, 170.0, CENTRE, &fr(c.nouveau, 1), P::EtroitGras, 62.0, ENCRE, 180.0);
                for (nom, x, d) in [("moins", 420.0, -0.5), ("plus", 686.0, 0.5)] {
                    let actif = d < 0.0 || c.nouveau < c.maximum() - 0.01;
                    if t.bouton(
                        nom,
                        r(x, 134.0, 80.0, 70.0),
                        if d < 0.0 { "\u{2212}" } else { "+" },
                        if actif { style(ENCRE, BLANC, 36.0) } else { style(ETEINT, GRIS, 36.0) },
                        actif,
                    ) {
                        self.faire(Commande::AjusterLimite(d));
                    }
                }
                t.ligne(
                    24.0,
                    234.0,
                    GAUCHE,
                    &format!("Il reste {} mm entre la limite et le bout de l’axe.", fr(c.mesure - c.nouveau, 1)),
                    P::Demi,
                    22.0,
                    ENCRE,
                    750.0,
                );
                self.coche(t, c, 260.0, "J’ai vérifié, cette limite me paraît juste.");
                let s = if c.verifie {
                    style(VERT, BLANC, 28.0).jauge(VERT_NUIT)
                } else {
                    style(Color32::from_rgb(0xD9, 0xA0, 0x28), ENCRE, 28.0)
                };
                if t.tenir(
                    "Enregistrer 3 s",
                    r(24.0, 352.0, 752.0, 104.0),
                    "Enregistrer dans la CNC",
                    if c.verifie { "Maintenir 3 secondes" } else { "Cochez d’abord la ligne" },
                    s,
                    3.0,
                    c.verifie && e.libre(),
                ) {
                    self.faire(Commande::EnregistrerLimite);
                }
            }
        }
    }

    fn stop(&self, t: &mut Toile, e: &Etat) {
        if t.bouton("Stop", r(548.0, 20.0, 228.0, 436.0), "Stop", style(ROUGE_TEXTE, BLANC, 44.0), true) {
            self.faire(Commande::ArreterDeplacement);
            // un Home ne s'arrête que par la remise à zéro de la carte
            if e.home_en_cours.is_some() || e.mach == Machine::Home {
                self.faire(Commande::Couper);
            }
        }
    }
    fn coche(&self, t: &mut Toile, c: &Calibrage, y: f32, texte: &str) {
        let q = r(24.0, y, 752.0, 72.0);
        let (oui, _) = t.touche("J’ai vérifié", q, true);
        t.aplat(q, BLANC, 11);
        t.rond(58.0, y + 36.0, c.verifie, ENCRE);
        t.ligne(86.0, y + 36.0, GAUCHE, texte, P::Demi, 23.0, ENCRE, 670.0);
        if oui {
            self.faire(Commande::CocherVerification);
        }
    }
    fn cote(&self, t: &Toile, e: &Etat, c: &Calibrage, x: f32, y: f32, encre: Color32) {
        t.ligne(x, y, GAUCHE, &format!("{} mm", fr(e.mpos[c.axe].abs(), 1)), P::EtroitGras, 56.0, encre, 230.0);
    }
    /// Le rail de l'axe vu de face : le Home, le chariot, et le capteur à atteindre.
    fn rail(&self, t: &Toile, e: &Etat, c: &Calibrage, m: Pos2) {
        let (demi, clair) = (98.0, Color32::from_rgb(0xD5, 0xE4, 0xF2));
        let couche = c.axe == 0;
        let p = |u: f32| if couche { pos2(m.x + demi * u, m.y) } else { pos2(m.x, m.y + demi * u) };
        let carre = |u: f32, a: f32, b: f32| {
            eframe::egui::Rect::from_center_size(
                p(u),
                if couche { eframe::egui::vec2(a, b) } else { eframe::egui::vec2(b, a) },
            )
        };
        t.aplat(carre(0.0, 2.0 * demi, 14.0), BLEU_NUIT, 6);
        let k = (e.mpos[c.axe].abs() / c.ancien.max(1.0)).clamp(0.0, 1.05) as f32;
        t.aplat(carre(-0.88 + 1.6 * k, 30.0, 60.0), clair, 6);
        t.aplat(carre(-1.08, 14.0, 34.0), clair, 3);
        t.aplat(carre(1.08, 18.0, 44.0), if e.capteurs[c.axe] { BLANC } else { JAUNE }, 4);
        let (h, b) = (p(-1.0), p(1.0));
        if couche {
            t.ligne(h.x, h.y + 54.0, CENTRE, "Home", P::Demi, 20.0, BLANC, 90.0);
            t.ligne(b.x, b.y + 54.0, CENTRE, BOUT[0], P::Demi, 20.0, BLANC, 110.0);
        } else {
            t.ligne(h.x + 42.0, h.y - 8.0, GAUCHE, "Home", P::Demi, 20.0, BLANC, 90.0);
            t.ligne(b.x + 42.0, b.y + 8.0, GAUCHE, BOUT[c.axe], P::Demi, 20.0, BLANC, 110.0);
        }
    }
}
