//! Les paramètres de l'écran et les mises à jour.

use super::*;

impl App {
    pub(super) fn vue_parametres(&mut self, t: &mut Toile, e: &Etat) {
        self.entete(t, "Paramètres");
        if t.bouton(
            "Quitter",
            r(404.0, 20.0, 236.0, 56.0),
            "Quitter vers le bureau",
            style(BLANC, ENCRE, 20.0),
            !e.usine(),
        ) {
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
        if let Some(i) = choix(
            t,
            88.0,
            "Mise en veille après",
            &[
                ("2 min", p.veille == 2),
                ("10 min", p.veille == 10),
                ("30 min", p.veille == 30),
                ("Jamais", p.veille == 0),
            ],
        ) {
            p.veille = d[i];
        }
        if let Some(i) = choix(t, 146.0, "Écran de veille", &[("Machine 3D", p.veille_3d), ("Horloge", !p.veille_3d)])
        {
            p.veille_3d = i == 0;
        }
        if let Some(i) = choix(t, 204.0, "Dessins 3D", &[("Animés", p.anime), ("Fixes", !p.anime)]) {
            p.anime = i == 0;
        }
        if let Some(i) = choix(t, 262.0, "Mises à jour", &[("Automatiques", p.maj_auto), ("À la main", !p.maj_auto)])
        {
            p.maj_auto = i == 0;
        }
        if self.p != avant {
            self.garder_parametres();
        }
        t.aplat(r(24.0, 384.0, 752.0, 76.0), BLANC, 11);
        t.ligne(24.0, 345.0, GAUCHE, "CNC", P::Demi, 23.0, ENCRE, 250.0);
        if t.bouton(
            "Limites",
            r(284.0, 320.0, 242.0, 50.0),
            "Mesurer les limites",
            style(BLEU, BLANC, 22.0),
            e.port.is_some() && !e.usine(),
        ) {
            self.page = Page::Limites;
        }
        if t.bouton("Journal", r(534.0, 320.0, 242.0, 50.0), "Journal de bord", style(BLEU, BLANC, 22.0), true) {
            (self.page, self.page_journal, self.journal_tel) = (Page::Journal, 0, false);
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
}
