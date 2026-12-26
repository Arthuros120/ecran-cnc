//! Le QR code qui ouvre gSender, ou la caméra, sur un téléphone.

use super::*;

impl App {
    pub(super) fn vue_telephone(&mut self, t: &mut Toile) {
        self.entete(t, "Téléphone et tablette");
        let hote = self
            .coeur
            .adresse()
            .or_else(|| ecran_cnc_coeur::ip_locale().map(|i| format!("{i}:{}", ecran_cnc_coeur::PORT_GSENDER)));
        let camera = self.camera && self.p.camera.is_some();
        let url = if camera { self.p.camera.clone() } else { hote.map(|h| format!("http://{h}")) };
        let carte = r(24.0, 96.0, 360.0, 360.0);
        t.aplat(carte, BLANC, 14);
        let Some(url) = url else {
            t.texte(48.0, 240.0, 312.0, "Le Pi n’est pas connecté au réseau.", P::Demi, 24.0, 31.0, ENCRE);
            return;
        };
        dessiner_qr(t, &url, carte, 312.0);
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
        for (i, l) in [
            "Mettez-le sur le Wi-Fi de la maison.",
            "Avec son appareil photo, visez le carré.",
            "Touchez le lien qui s’affiche.",
        ]
        .into_iter()
        .enumerate()
        {
            t.ligne(408.0, y + 1.0, HAUT, &(i + 1).to_string(), P::EtroitGras, 28.0, BLEU, 30.0);
            y += t.texte(434.0, y, 346.0, l, P::Demi, 21.0, 28.0, ENCRE) + 8.0;
        }
        t.ligne(408.0, y + 24.0, GAUCHE, url.trim_start_matches("http://"), P::EtroitGras, 34.0, BLEU, 368.0);
        if !camera {
            let q = r(408.0, 380.0, 368.0, 76.0);
            t.aplat(q, JAUNE, 11);
            t.texte(
                424.0,
                390.0,
                340.0,
                "gSender commande vraiment la machine. Restez à côté de la CNC.",
                P::Demi,
                21.0,
                27.0,
                ENCRE,
            );
        }
    }
}

/// Un QR code noir, centré dans `carte`, de `cote` points au plus.
pub(super) fn dessiner_qr(t: &Toile, url: &str, carte: Rect, cote: f32) {
    if let Ok(qr) = qrcodegen::QrCode::encode_text(url, qrcodegen::QrCodeEcc::Medium) {
        let n = qr.size();
        let c = (cote / n as f32).floor();
        let o = carte.center() - vec2(1.0, 1.0) * (c * n as f32 / 2.0);
        for y in 0..n {
            for x in (0..n).filter(|&x| qr.get_module(x, y)) {
                t.aplat(r(o.x.round() + x as f32 * c, o.y.round() + y as f32 * c, c, c), Color32::BLACK, 0);
            }
        }
    }
}
