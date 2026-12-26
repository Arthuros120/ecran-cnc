//! L'accueil : l'état de la machine, le fichier, et les raccourcis.

use super::*;

impl App {
    pub(super) fn vue_accueil(&mut self, t: &mut Toile, f: &mut Frame, e: &Etat) {
        t.aplat(PLEIN, FOND, 0);
        crate::ui::essai::titre("Accueil");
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
        let texte = if e.fait >= 6 && e.home {
            "Voir et démarrer"
        } else if e.fait > 0 {
            "Continuer la préparation"
        } else {
            "Préparer l’usinage"
        };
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
                t.ligne(
                    q.center().x,
                    y + 63.0,
                    CENTRE,
                    if e.home { "Maintenir" } else { "Après le Home" },
                    P::Moyen,
                    18.0,
                    GRIS,
                    156.0,
                );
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
}
