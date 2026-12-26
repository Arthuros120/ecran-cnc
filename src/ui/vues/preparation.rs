//! La préparation guidée, étape par étape, puis le panneau « Tout est prêt ».

use super::*;

impl App {
    pub(super) fn vue_preparer(&mut self, t: &mut Toile, f: &mut Frame, e: &Etat) {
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
            t.ligne(
                72.0,
                q.center().y,
                GAUCHE,
                nom,
                P::Demi,
                21.0,
                if ici {
                    BLANC
                } else if fait {
                    ENCRE
                } else {
                    GRIS
                },
                168.0,
            );
        }
        let q = r(260.0, 20.0, 520.0, 440.0);
        if e.fait >= 6 {
            return self.panneau_pret(t, f, e, q);
        }
        t.aplat(q, BLEU, 14);
        self.etape(t, f, e);
    }

    pub(super) fn etape(&mut self, t: &mut Toile, f: &mut Frame, e: &Etat) {
        let libre = e.libre();
        let peut_home = libre || (e.mach == Machine::Alarm && !e.usine());
        let (titre, clip, aide) = match e.fait {
            0 => ("Faire le Home", Clip::Home, "Dégagez la machine. Le Z monte, puis X et Y vont en butée."),
            1 => ("Brider la pièce", Clip::Piece, "Poussez la pièce contre la butée, puis serrez les brides."),
            2 => (
                "Zéro X et Y",
                Clip::Zero,
                "Pièce contre la butée\u{a0}? Gardez le zéro en mémoire. Sinon, réglez un autre coin.",
            ),
            3 if e.palpe => (
                "Même fraise\u{a0}?",
                Clip::Fraise,
                "Même fraise, même épaisseur de pièce\u{a0}? Le palpage d’avant reste bon. Sinon, refaites-le.",
            ),
            3 => {
                ("Monter la fraise", Clip::Fraise, "Serrez la fraise, puis amenez-la 5 à 10 mm au-dessus de la pièce.")
            }
            4 if e.essai_contact < 2 && e.contact => {
                ("Tester le contact", Clip::Contact, "Contact vu\u{a0}! Écartez maintenant la cale de la fraise.")
            }
            4 if e.essai_contact < 2 => (
                "Tester le contact",
                Clip::Contact,
                "Mettez la pince sur la fraise, puis touchez la fraise avec la cale.",
            ),
            4 if e.contact => ("Palper le Z", Clip::Palper, "La cale touche déjà la fraise. Écartez-les."),
            4 => ("Palper le Z", Clip::Palper, "Contact vérifié. Posez la cale sur la pièce, juste sous la fraise."),
            _ => ("Tout retirer", Clip::Retirer, "Enlevez la pince et la cale. Rien ne doit rester sur la pièce."),
        };
        t.titre(280.0, 34.0, titre, 36.0, BLANC);
        if e.arret {
            let quoi = if e.fait == 0 {
                "La machine a été arrêtée."
            } else {
                "Usinage arrêté. Le Home et le zéro sont gardés."
            };
            t.ligne(280.0, 77.0, GAUCHE, quoi, P::Demi, 18.0, Color32::from_rgb(0xFF, 0xD8, 0x8A), 350.0);
        }
        if e.fait > 0 {
            self.bouton_fichier(t, e, CONTOUR);
        }
        let image = r(280.0, 86.0, 240.0, 232.0);
        if let Some(i) = self.scene(f, &t.ui.ctx().clone(), clip, image, e) {
            if clip == Clip::Home {
                t.image(i, image)
            } else {
                t.vignette(i, image, Color32::from_rgb(0x2E, 0x68, 0xA8))
            }
        }
        let h = t.hauteur(224.0, aide, P::Demi, 24.0, 31.0);
        t.texte(536.0, 204.0 - h / 2.0, 228.0, aide, P::Demi, 24.0, 31.0, BLANC);

        let (seul, un, deux) =
            (r(280.0, 332.0, 480.0, 108.0), r(280.0, 332.0, 233.0, 108.0), r(527.0, 332.0, 233.0, 108.0));
        let suivant = |app: &App| app.faire(Commande::EtapeSuivante);
        match e.fait {
            0 => {
                if t.tenir(
                    "Lancer le Home",
                    seul,
                    "Lancer le Home",
                    "Maintenir appuyé",
                    eteint(SUR_BLEU, peut_home),
                    TENIR,
                    peut_home,
                ) {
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
            3 if e.palpe => {
                if t.bouton("Refaire le palpage", un, "Refaire", CONTOUR, true) {
                    self.faire(Commande::RefairePalpage);
                }
                if t.bouton("Garder le palpage", deux, "Garder", eteint(SUR_BLEU, libre), libre) {
                    self.faire(Commande::GarderPalpage);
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
                t.libelle(
                    seul,
                    if e.contact { "Contact vu" } else { "En attente du contact" },
                    None,
                    style(BLEU, if e.contact { ENCRE } else { BLANC }, 28.0),
                );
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

    pub(super) fn panneau_pret(&mut self, t: &mut Toile, f: &mut Frame, e: &Etat, q: Rect) {
        let non = e.empechement();
        let (fond, encre) = if non.is_some() { (BLANC, ENCRE) } else { (VERT, BLANC) };
        t.aplat(q, fond, 14);
        let bouge = e.deplace();
        let contour = e.trajet && e.contour;
        t.titre(280.0, 34.0, if contour { "Contour en cours" } else { non.unwrap_or("Tout est prêt") }, 36.0, encre);
        if !bouge {
            self.bouton_fichier(t, e, if non.is_some() { style(BLEU, BLANC, 20.0) } else { CONTOUR });
        }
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
        if t.tenir(
            "Contour",
            r(280.0, 332.0, 233.0, 108.0),
            "Voir le contour",
            "Maintenir appuyé",
            s,
            TENIR,
            e.peut_contour(),
        ) {
            self.faire(Commande::Contour);
        }
        let s = if non.is_some() { style(ETEINT, GRIS, 32.0) } else { SUR_BLEU.jauge(jauge) };
        if t.tenir("Démarrer", r(527.0, 332.0, 233.0, 108.0), "Démarrer", "Maintenir appuyé", s, TENIR, non.is_none())
        {
            self.faire(Commande::Demarrer);
        }
    }

    /// Charger un fichier, ou en changer, sans quitter la préparation.
    fn bouton_fichier(&mut self, t: &mut Toile, e: &Etat, s: Style) {
        let s = Style { taille: 20.0, ..s };
        if t.bouton("Fichier", r(636.0, 26.0, 124.0, 46.0), "Fichier", eteint(s, e.libre()), e.libre()) {
            self.aller(Page::Fichiers);
        }
    }

    pub(super) fn dessiner_trajet(&mut self, t: &Toile, f: &mut Frame, e: &Etat, q: Rect, avance: f32, fraise: bool) {
        self.dessiner_contenu(t, f, &e.contenu, q, avance, fraise.then(|| e.wpos.map(|v| v as f32)));
    }
    pub(super) fn dessiner_contenu(
        &mut self,
        t: &Toile,
        f: &mut Frame,
        c: &Arc<Fichier>,
        q: Rect,
        avance: f32,
        p: Option<[f32; 3]>,
    ) {
        let ppp = t.ui.ctx().pixels_per_point();
        let taille = [(q.width() * ppp).round() as i32, (q.height() * ppp).round() as i32];
        if let Some(i) = self.atelier.as_mut().and_then(|a| a.trajet(c, avance, p, taille, f)) {
            t.image(i, q);
        }
    }
}
