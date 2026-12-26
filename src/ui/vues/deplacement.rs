//! Déplacer la fraise : la roue à 8 directions, le Z, et le zéro de la pièce.

use super::*;

impl App {
    pub(super) fn vue_deplacer(&mut self, t: &mut Toile, e: &Etat, zero: bool) {
        t.aplat(PLEIN, FOND, 0);
        let bouge = e.deplace();
        t.titre(24.0, 34.0, if zero { "Aller au coin de la pièce" } else { "Déplacer la fraise" }, 32.0, ENCRE);
        if bouge {
            if t.bouton("Stop", r(592.0, 20.0, 184.0, 64.0), "Stop", style(ROUGE_TEXTE, BLANC, 28.0), true) {
                self.faire(Commande::ArreterDeplacement);
            }
        } else {
            if zero
                && t.tenir_court(
                    "Zéro ici",
                    r(480.0, 20.0, 148.0, 64.0),
                    style(VERT, BLANC, 22.0).jauge(VERT_NUIT),
                    e.libre(),
                )
            {
                self.faire(Commande::ZeroXY);
                self.page = Page::Preparer;
            }
            if t.bouton("Terminé", r(640.0, 20.0, 136.0, 64.0), if zero { "Annuler" } else { "Terminé" }, BARRE, true)
            {
                self.page = self.retour;
            }
        }
        if let Some([x, y]) = self.roue(t, pos2(204.0, 276.0), bouge) {
            self.faire(Commande::Deplacer([x * self.pas, y * self.pas, 0.0]));
        }
        for (id, sens, y) in [("monter", 1.0, 92.0), ("descendre", -1.0, 280.0)] {
            let q = r(400.0, y, 98.0, 180.0);
            let (appui, tenu) = t.appui(id, q);
            t.aplat(q, if tenu { BLEU_NUIT } else { BLEU }, 16);
            let (m, k) = (q.center(), sens as f32);
            fleche(t, m - vec2(0.0, 46.0 * k), vec2(0.0, -k), 15.0, BLANC);
            t.ligne(
                m.x,
                m.y + 4.0 * k,
                CENTRE,
                if sens > 0.0 { "Z +" } else { "Z \u{2212}" },
                P::Gras,
                32.0,
                BLANC,
                80.0,
            );
            t.ligne(m.x, m.y + 44.0 * k, CENTRE, id, P::Demi, 18.0, BLANC, 84.0);
            if appui {
                self.faire(Commande::Deplacer([0.0, 0.0, sens * self.pas]));
            }
        }
        t.ligne(512.0, 108.0, GAUCHE, "Distance par appui, en mm", P::Moyen, 20.0, GRIS, 264.0);
        for (i, v) in [0.1, 1.0, 10.0].into_iter().enumerate() {
            let choisi = self.pas == v;
            let s = if choisi { style(ENCRE, BLANC, 28.0) } else { style(BLANC, ENCRE, 28.0).bord(ENCRE) };
            let nom = v.to_string().replace('.', ",");
            if t.bouton(&format!("pas {nom}"), r(512.0 + 91.0 * i as f32, 130.0, 82.0, 72.0), &nom, s, true) {
                self.pas = v;
            }
        }
        for (i, a) in ["X", "Y", "Z"].into_iter().enumerate() {
            let y = 236.0 + 47.0 * i as f32;
            t.ligne(512.0, y, GAUCHE, a, P::Etroit, 44.0, GRIS, 60.0);
            t.ligne(776.0, y, DROITE, &fr(e.wpos[i], 1), P::Etroit, 44.0, ENCRE, 220.0);
        }
        // pour vérifier le zéro de la pièce : la fraise monte, puis X et Y y vont
        let actif = e.libre() && e.home;
        let s = if actif { style(BLEU, BLANC, 25.0) } else { style(ETEINT, GRIS, 25.0) };
        if t.tenir(
            "Zéro X Y",
            r(512.0, 366.0, 264.0, 94.0),
            "Aller au zéro X Y",
            if e.home { "Maintenir appuyé" } else { "Après le Home" },
            s,
            TENIR,
            actif,
        ) {
            self.faire(Commande::AllerAuZero);
        }
    }
    /// La roue de déplacement : 8 directions autour du pas choisi. Rend la direction dès l'appui, une seule fois.
    /// Pendant un mouvement, le centre devient un bouton Stop.
    pub(super) fn roue(&mut self, t: &mut Toile, m: Pos2, bouge: bool) -> Option<[f64; 2]> {
        const BORD: f32 = 184.0;
        const DEHORS: f32 = 167.0;
        const DEDANS: f32 = 66.0;
        t.forme(Shape::circle_filled(m, BORD, ENCRE));
        // graduée comme la manivelle d'une machine
        for i in 0..72 {
            let u = eframe::egui::Vec2::angled(i as f32 * 5f32.to_radians());
            let l = if i % 9 == 0 { 10.0 } else { 5.0 };
            t.forme(Shape::line_segment([m + u * (BORD - 3.5), m + u * (BORD - 3.5 - l)], Stroke::new(1.6, TRAIT)));
        }
        let quart = std::f32::consts::FRAC_PI_4;
        let (parti, tenu) = t.appui_ou("roue", Rect::from_center_size(m, vec2(2.0 * BORD, 2.0 * BORD)));
        // le secteur du doigt, compté depuis X + dans le sens de l'horloge
        let secteur = |p: Pos2| {
            let v = p - m;
            (DEDANS - 4.0..=BORD).contains(&v.length()).then(|| (v.angle() / quart).round().rem_euclid(8.0) as usize)
        };
        let (parti, tenu) = (parti.and_then(secteur), tenu.and_then(secteur));
        const NOMS: [(&str, [f64; 2]); 8] = [
            ("X +", [1.0, 0.0]),
            ("X + Y \u{2212}", [1.0, -1.0]),
            ("Y \u{2212}", [0.0, -1.0]),
            ("X \u{2212} Y \u{2212}", [-1.0, -1.0]),
            ("X \u{2212}", [-1.0, 0.0]),
            ("X \u{2212} Y +", [-1.0, 1.0]),
            ("Y +", [0.0, 1.0]),
            ("X + Y +", [1.0, 1.0]),
        ];
        for (i, (nom, _)) in NOMS.iter().enumerate() {
            let u = eframe::egui::Vec2::angled(quart * i as f32);
            let droit = i % 2 == 0;
            let fond = match (tenu == Some(i), droit) {
                (true, _) => BLEU_PALE,
                (_, true) => BLEU,
                _ => Color32::from_rgb(0x33, 0x46, 0x5A),
            };
            let encre = if tenu == Some(i) { ENCRE } else { BLANC };
            part(t, m, quart * i as f32, quart / 2.0, DEDANS, DEHORS, fond);
            crate::ui::essai::bouton(nom, Rect::from_center_size(m + u * 116.0 + t.o, vec2(8.0, 8.0)), true);
            if droit {
                fleche(t, m + u * 149.0, u, 11.0, encre);
                t.ligne((m + u * 111.0).x, (m + u * 111.0).y, CENTRE, nom, P::Gras, 31.0, encre, 80.0);
            } else {
                t.forme(Shape::line_segment([m + u * 90.0, m + u * 128.0], Stroke::new(6.0, encre)));
                fleche(t, m + u * 130.0, u, 17.0, encre);
            }
        }
        if bouge {
            let q = Rect::from_center_size(m, vec2(84.0, 84.0));
            let (stop, tenu) = t.appui("Stop au centre", q);
            t.forme(Shape::circle_filled(m, 58.0, if tenu { ROUGE } else { ROUGE_TEXTE }));
            t.ligne(m.x, m.y, CENTRE, "Stop", P::Gras, 32.0, BLANC, 100.0);
            if stop {
                self.faire(Commande::ArreterDeplacement);
            }
        } else {
            t.forme(Shape::circle_filled(m, 58.0, BLANC));
            t.ligne(m.x, m.y - 8.0, CENTRE, &self.pas.to_string().replace('.', ","), P::EtroitGras, 58.0, ENCRE, 100.0);
            t.ligne(m.x, m.y + 31.0, CENTRE, "mm", P::Demi, 20.0, GRIS, 100.0);
        }
        parti.map(|i| NOMS[i].1)
    }
}
