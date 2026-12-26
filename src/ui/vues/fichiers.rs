//! Choisir un fichier G-code du Pi, avec l'aperçu de son tracé.

use super::*;

impl App {
    pub(super) fn vue_fichiers(&mut self, t: &mut Toile, f: &mut Frame, e: &Etat) {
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
        let (texte, ok) = if deja {
            ("Déjà chargé", false)
        } else if !e.libre() {
            ("La machine bouge", false)
        } else {
            ("Charger", true)
        };
        if t.bouton("Charger", r(416.0, 354.0, 340.0, 84.0), texte, eteint(style(BLANC, ENCRE, 30.0), ok), ok) {
            self.faire(Commande::Charger(a));
            // choisi pendant la préparation : on y retourne
            self.page = if self.retour == Page::Preparer { Page::Preparer } else { Page::Accueil };
        }
    }
}
