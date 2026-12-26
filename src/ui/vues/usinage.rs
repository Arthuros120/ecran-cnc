//! Pendant que la machine travaille : usinage, Home, palpage, attente, alarme, pièce terminée.

use super::*;

impl App {
    pub(super) fn vue_travail(&mut self, t: &mut Toile, f: &mut Frame, e: &Etat) {
        let pause = e.flux == Flux::Paused;
        let (fond, encre, creux) =
            if pause { (JAUNE, ENCRE, Color32::from_rgb(0xB8, 0x7F, 0x00)) } else { (VERT, BLANC, VERT_NUIT) };
        t.aplat(PLEIN, fond, 0);
        let titre = if e.stop_en_cours {
            "Arrêt en cours"
        } else if pause {
            "En pause"
        } else {
            "Usinage en cours"
        };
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

    pub(super) fn vue_mouvement(&mut self, t: &mut Toile, f: &mut Frame, e: &Etat) {
        let home = e.home_en_cours.is_some();
        t.aplat(PLEIN, VERT, 0);
        crate::ui::essai::titre(if home { "Home en cours" } else { "Palpage en cours" });
        t.ligne(
            24.0,
            62.0,
            GAUCHE,
            if home { "Home en cours" } else { "Palpage en cours" },
            P::EtroitGras,
            74.0,
            BLANC,
            500.0,
        );
        let image = r(24.0, 122.0, 282.0, 334.0);
        if let Some(i) = self.scene(f, &t.ui.ctx().clone(), if home { Clip::Home } else { Clip::Palper }, image, e) {
            if home {
                t.image(i, image)
            } else {
                t.vignette(i, image, Color32::from_rgb(0x1B, 0x7A, 0x64))
            }
        }
        let n = if home {
            "Le Z monte, puis la machine va en butée. Ne touchez à rien."
        } else {
            "La fraise descend doucement jusqu’à la cale. Ne touchez à rien."
        };
        let h = t.hauteur(204.0, n, P::Demi, 26.0, 34.0);
        t.texte(322.0, 286.0 - h / 2.0, 206.0, n, P::Demi, 26.0, 34.0, BLANC);
        if t.bouton("Arrêter", r(548.0, 20.0, 228.0, 440.0), "Arrêter", style(BLANC, ROUGE_TEXTE, 40.0), true) {
            self.faire(Commande::Couper);
        }
    }

    pub(super) fn vue_attente(&mut self, t: &mut Toile) {
        t.aplat(PLEIN, JAUNE, 0);
        crate::ui::essai::titre("En attente");
        t.ligne(24.0, 160.0, GAUCHE, "En attente", P::EtroitGras, 112.0, ENCRE, 500.0);
        t.texte(
            24.0,
            236.0,
            480.0,
            "Un mouvement est resté en pause. Terminez-le ou annulez-le.",
            P::Demi,
            28.0,
            38.0,
            ENCRE,
        );
        if t.tenir("Terminer", r(548.0, 20.0, 228.0, 284.0), "Terminer", "Maintenir appuyé", REPRENDRE, TENIR, true) {
            self.faire(Commande::Continuer);
        }
        if t.tenir("Annuler", r(548.0, 320.0, 228.0, 140.0), "Annuler", "Maintenir appuyé", ARRETER, TENIR, true) {
            self.faire(Commande::Couper);
        }
    }

    pub(super) fn vue_alarme(&mut self, t: &mut Toile, e: &Etat) {
        let code = e.alarme.as_deref().unwrap_or("");
        t.aplat(PLEIN, ROUGE, 0);
        crate::ui::essai::titre("Alarme");
        t.ligne(24.0, 72.0, GAUCHE, "Alarme", P::EtroitGras, 112.0, BLANC, 700.0);
        t.texte(24.0, 134.0, 750.0, alarme(code), P::Gras, 28.0, 36.0, BLANC);
        let palpage = matches!(code, "4" | "5");
        let l = [
            if palpage {
                "Vérifiez la pince, la cale et la hauteur de la fraise."
            } else {
                "Regardez ce qui a bloqué et dégagez la fraise."
            },
            "Relâchez l’arrêt d’urgence s’il est enfoncé.",
            "Refaites le Home, puis le palpage.",
        ];
        for (i, x) in l.into_iter().enumerate() {
            t.ligne(24.0, 206.0 + 38.0 * i as f32, GAUCHE, &format!("{}.  {x}", i + 1), P::Demi, 24.0, BLANC, 750.0);
        }
        let qui = self.p.contact.as_ref().map_or("demandez de l’aide".into(), |c| format!("appelez {c}"));
        t.texte(24.0, 372.0, 400.0, &format!("Alarme n° {code}. En cas de doute, {qui}."), P::Moyen, 22.0, 28.0, BLANC);
        if t.tenir(
            "Refaire le Home",
            r(456.0, 344.0, 320.0, 112.0),
            "Refaire le Home",
            "Maintenir appuyé",
            ARRETER,
            TENIR,
            true,
        ) {
            self.page = Page::Preparer;
            self.faire(Commande::Home);
        }
    }

    pub(super) fn vue_fini(&mut self, t: &mut Toile, e: &Etat) {
        let Some((nom, ms)) = &e.fini else { return };
        t.aplat(PLEIN, BLEU, 0);
        crate::ui::essai::titre("Pièce terminée");
        t.ligne(24.0, 72.0, GAUCHE, "Pièce terminée", P::EtroitGras, 112.0, BLANC, 750.0);
        t.ligne(
            24.0,
            158.0,
            GAUCHE,
            &format!("{nom}, usiné en {} min", (ms / 60000.0).round().max(1.0)),
            P::Gras,
            28.0,
            BLANC,
            750.0,
        );
        t.texte(
            24.0,
            196.0,
            740.0,
            "Attendez que la broche soit arrêtée avant de retirer la pièce.",
            P::Moyen,
            26.0,
            34.0,
            BLANC,
        );
        t.texte(
            24.0,
            240.0,
            740.0,
            "Pour finir la séance, touchez Disconnect dans gSender.",
            P::Moyen,
            22.0,
            30.0,
            BLANC,
        );
        let vers = |app: &mut App, p: Page| {
            app.faire(Commande::PieceSuivante);
            app.page = p;
        };
        if t.bouton("Menu", r(24.0, 328.0, 240.0, 128.0), "Menu", CONTOUR, true) {
            vers(self, Page::Accueil);
        }
        if t.bouton("Autre pièce", r(280.0, 328.0, 496.0, 128.0), "Autre pièce", style(BLANC, BLEU_NUIT, 34.0), true)
        {
            vers(self, Page::Preparer);
        }
    }
}
