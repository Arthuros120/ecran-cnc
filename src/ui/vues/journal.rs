//! Le journal de bord : ce qui est arrivé à la machine, et le QR code pour le lire sur un téléphone.

use super::telephone::dessiner_qr;
use super::*;
use ecran_cnc_coeur::journal::PORT;

impl App {
    pub(super) fn vue_journal(&mut self, t: &mut Toile) {
        const PAR_PAGE: usize = 8;
        self.entete(t, "Journal de bord");
        let s = if self.journal_tel { style(ENCRE, BLANC, 20.0) } else { style(BLANC, ENCRE, 20.0) };
        if t.bouton("Sur téléphone", r(404.0, 20.0, 236.0, 56.0), "Lire sur téléphone", s, true) {
            self.journal_tel = !self.journal_tel;
        }
        if !self.journal_tel {
            self.service_journal = None;
        } else if self.service_journal.is_none() {
            self.service_journal = self.coeur.servir_journal();
        }
        if self.journal_tel {
            return self.vue_journal_telephone(t);
        }
        let lignes = self.coeur.journal();
        let carte = r(24.0, 92.0, 752.0, 300.0);
        t.aplat(carte, BLANC, 14);
        let pages = lignes.len().div_ceil(PAR_PAGE).max(1);
        self.page_journal = self.page_journal.min(pages - 1);
        for (i, l) in lignes.iter().skip(self.page_journal * PAR_PAGE).take(PAR_PAGE).enumerate() {
            let y = 116.0 + 36.0 * i as f32;
            t.ligne(44.0, y, GAUCHE, &l.date(), P::Demi, 19.0, GRIS, 120.0);
            let grave = l.texte.starts_with("Alarme") || l.texte.contains("déconnectée") || l.texte.contains("plus.");
            t.ligne(170.0, y, GAUCHE, &l.texte, P::Demi, 20.0, if grave { ROUGE } else { ENCRE }, 590.0);
        }
        if lignes.is_empty() {
            t.ligne(44.0, 116.0, GAUCHE, "Rien pour l’instant.", P::Demi, 21.0, GRIS, 600.0);
        }
        for (nom, x, d, ok) in
            [("Récents", 24.0, -1isize, self.page_journal > 0), ("Anciens", 640.0, 1, self.page_journal + 1 < pages)]
        {
            let s = if ok { style(ENCRE, BLANC, 20.0) } else { style(ETEINT, GRIS, 20.0) };
            if t.bouton(nom, r(x, 404.0, 136.0, 52.0), nom, s, ok) {
                self.page_journal = (self.page_journal as isize + d) as usize;
            }
        }
        t.ligne(400.0, 430.0, CENTRE, &format!("{} sur {pages}", self.page_journal + 1), P::Demi, 19.0, GRIS, 200.0);
    }

    fn vue_journal_telephone(&mut self, t: &mut Toile) {
        let carte = r(24.0, 96.0, 360.0, 360.0);
        t.aplat(carte, BLANC, 14);
        let url = ecran_cnc_coeur::ip_locale()
            .filter(|_| self.service_journal.is_some())
            .map(|i| format!("http://{i}:{PORT}"));
        let Some(url) = url else {
            let quoi = if self.service_journal.is_some() {
                "Le Pi n’est pas connecté au réseau."
            } else {
                "La page du journal n’a pas pu s’ouvrir."
            };
            t.texte(48.0, 240.0, 312.0, quoi, P::Demi, 24.0, 31.0, ENCRE);
            return;
        };
        dessiner_qr(t, &url, carte, 312.0);
        let mut y = 100.0;
        for (i, l) in [
            "Mettez le téléphone sur le Wi-Fi de la maison.",
            "Avec son appareil photo, visez le carré.",
            "Touchez le lien : le journal s’affiche. Il peut se copier et s’envoyer.",
        ]
        .into_iter()
        .enumerate()
        {
            t.ligne(408.0, y + 1.0, HAUT, &(i + 1).to_string(), P::EtroitGras, 28.0, BLEU, 30.0);
            y += t.texte(434.0, y, 346.0, l, P::Demi, 21.0, 28.0, ENCRE) + 8.0;
        }
        t.ligne(408.0, y + 24.0, GAUCHE, url.trim_start_matches("http://"), P::EtroitGras, 34.0, BLEU, 368.0);
        let q = r(408.0, 380.0, 368.0, 76.0);
        t.aplat(q, JAUNE, 11);
        t.texte(
            424.0,
            390.0,
            340.0,
            "La page se ferme quand on quitte cet écran. Elle ne commande rien.",
            P::Demi,
            21.0,
            27.0,
            ENCRE,
        );
    }
}
