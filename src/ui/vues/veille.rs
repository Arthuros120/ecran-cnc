//! L'écran de veille.

use super::*;

impl App {
    pub(in crate::ui) fn vue_veille(&mut self, t: &mut Toile, f: &mut Frame, e: &Etat) {
        let ctx = t.ui.ctx().clone();
        crate::ui::essai::titre("Veille");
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
        let etat = if !e.lien {
            "gSender ne répond pas"
        } else if e.port.is_none() {
            "CNC déconnectée"
        } else {
            "CNC au repos"
        };
        t.ligne(
            x + dx + 4.0,
            (if anime { 300.0 } else { 335.0 }) + dy,
            GAUCHE,
            etat,
            P::Demi,
            26.0,
            Color32::from_rgb(0x8A, 0x96, 0xA3),
            400.0,
        );
        // le premier appui réveille seulement
        if t.touche("Réveiller", tout, true).0 {
            self.veille = None;
        }
    }
}
