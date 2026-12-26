//! Quand gSender ne répond pas, ou qu'aucune CNC n'y est connectée.

use super::*;

impl App {
    pub(super) fn vue_absente(&mut self, t: &mut Toile, titre: &str, aide: &str) {
        t.aplat(PLEIN, ENCRE, 0);
        t.ligne(44.0, 124.0, GAUCHE, &heure(), P::Etroit, 210.0, BLANC, 700.0);
        t.titre(48.0, 236.0, titre, 32.0, BLANC);
        t.texte(48.0, 282.0, 700.0, aide, P::Moyen, 24.0, 32.0, Color32::from_rgb(0xC3, 0xCE, 0xD9));
        self.annexes(t);
    }
    pub(super) fn annexes(&mut self, t: &mut Toile) {
        let s = style(SOMBRE, BLANC, 24.0);
        if t.bouton("Téléphone", r(48.0, 376.0, 340.0, 76.0), "Téléphone et tablette", s, true) {
            self.aller(Page::Telephone);
        }
        if t.bouton("Paramètres", r(404.0, 376.0, 220.0, 76.0), "Paramètres", s, true) {
            self.aller(Page::Parametres);
        }
    }

    /// Aucune CNC dans gSender : on choisit la sienne parmi ce qui est branché.
    pub(super) fn vue_deconnectee(&mut self, t: &mut Toile, e: &Etat) {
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
            t.ligne(
                400.0,
                196.0,
                CENTRE,
                &format!("Connexion à {}", p.rsplit('/').next().unwrap_or(p)),
                P::Gras,
                30.0,
                BLANC,
                660.0,
            );
            return;
        }
        let Some(l) = &e.peripheriques else { return aide(t, "Recherche des périphériques branchés…") };
        let autres = l.iter().filter(|p| !p.cnc).count();
        if autres == 0 {
            self.autres_ports = false;
        }
        let montre: Vec<_> = l.iter().filter(|p| p.cnc != self.autres_ports).collect();
        aide(
            t,
            match (self.autres_ports, montre.len()) {
                (true, _) => "gSender ne reconnaît pas de CNC sur ces ports.",
                (_, 0) => "Aucune CNC trouvée. Allumez-la et vérifiez son câble USB. Elle apparaîtra ici toute seule.",
                (_, 1) => "Touchez le bouton pour la connecter dans gSender.",
                _ => "Touchez la vôtre pour la connecter dans gSender.",
            },
        );
        // une seule : un grand bouton ; plusieurs : deux colonnes
        let seule = montre.len() == 1 && !self.autres_ports;
        for (i, p) in montre.into_iter().take(4).enumerate() {
            let q = if seule {
                r(48.0, 144.0, 704.0, 152.0)
            } else {
                r(48.0 + 360.0 * (i % 2) as f32, 144.0 + 112.0 * (i / 2) as f32, 344.0, 100.0)
            };
            let (oui, tenu) = t.touche(&format!("Connecter {}", p.nom()), q, true);
            let fond = if p.cnc { BLEU } else { SOMBRE };
            t.aplat(q, if tenu { BLEU_NUIT } else { fond }, 14);
            let titre = match (seule, p.cnc) {
                (true, _) => "Connecter la CNC".to_string(),
                (_, true) => format!("CNC sur {}", p.nom()),
                _ => p.nom().to_string(),
            };
            t.ligne(
                q.center().x,
                q.center().y - 15.0,
                CENTRE,
                &titre,
                P::Gras,
                if seule { 38.0 } else { 27.0 },
                BLANC,
                q.width() - 32.0,
            );
            let detail = if seule {
                format!("USB, port {}", p.nom())
            } else if p.cnc {
                "Prise USB".into()
            } else {
                "Essayer quand même".into()
            };
            t.ligne(
                q.center().x,
                q.center().y + if seule { 26.0 } else { 20.0 },
                CENTRE,
                &detail,
                P::Moyen,
                20.0,
                BLANC,
                q.width() - 32.0,
            );
            if oui {
                self.faire(Commande::Connecter(p.port.clone()));
            }
        }
        if autres > 0
            && t.bouton(
                "Autres ports",
                r(640.0, 376.0, 112.0, 76.0),
                if self.autres_ports { "Retour" } else { "Autres\nports" },
                style(SOMBRE, BLANC, 22.0),
                true,
            )
        {
            self.autres_ports ^= true;
        }
    }
}
