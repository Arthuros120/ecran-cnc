//! Les configurations enregistrées : versions numérotées des réglages de la carte.

use super::*;

impl App {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn tableau(
        t: &Toile,
        x: f32,
        y: f32,
        l: f32,
        lignes: &[[String; 3]],
        max: usize,
        c: Color32,
        doux: Color32,
    ) -> f32 {
        let mut y = y;
        for [n, a, b] in lignes.iter().take(max) {
            t.ligne(x, y, HAUT, n, P::Moyen, 20.0, c, l - 190.0);
            t.ligne(x + l - 96.0, y, Align2::RIGHT_TOP, a, P::Moyen, 20.0, doux, 90.0);
            t.ligne(x + l, y, Align2::RIGHT_TOP, b, P::Gras, 20.0, c, 90.0);
            y += 31.0;
        }
        if lignes.len() > max {
            let n = lignes.len() - max;
            t.ligne(x, y, HAUT, &format!("et {n} autre{}", if n > 1 { "s" } else { "" }), P::Moyen, 19.0, doux, l);
            y += 25.0;
        }
        y
    }

    pub(super) fn vue_configs(&mut self, t: &mut Toile, e: &Etat) {
        let compte = |n: usize| format!("{n} changement{}", if n > 1 { "s" } else { "" });
        let der = self.configs.versions.last().cloned();
        if let Some((c, vu)) = self.configs.fige.clone() {
            t.aplat(PLEIN, JAUNE, 0);
            let l = der.as_ref().map(|d| ecarts(&d.config, &c)).unwrap_or_default();
            t.titre(
                24.0,
                20.0,
                &format!("Enregistrer la version {}\u{a0}?", der.as_ref().map_or(1, |d| d.numero + 1)),
                36.0,
                ENCRE,
            );
            let sous = der.as_ref().map_or(
                format!("Première version\u{a0}: {} réglages et le zéro de la pièce.", c.reglages.len()),
                |d| format!("{} depuis la version {}", compte(l.len()), d.numero),
            );
            t.ligne(24.0, 70.0, HAUT, &sous, P::Demi, 21.0, ENCRE, 750.0);
            Self::tableau(t, 24.0, 108.0, 752.0, &l, 4, ENCRE, Color32::from_rgb(0x4A, 0x36, 0x00));
            let q = r(24.0, 264.0, 752.0, 72.0);
            let (oui, _) = t.touche("J’ai vérifié", q, true);
            t.aplat(q, BLANC, 11);
            t.rond(58.0, 300.0, vu, ENCRE);
            t.ligne(
                86.0,
                300.0,
                GAUCHE,
                "J’ai vérifié ces valeurs, la CNC marche bien avec.",
                P::Demi,
                22.0,
                ENCRE,
                670.0,
            );
            if oui {
                self.configs.fige.as_mut().unwrap().1 = !vu;
            }
            if t.bouton(
                "Annuler",
                r(24.0, 352.0, 220.0, 104.0),
                "Annuler",
                style(Color32::TRANSPARENT, ENCRE, 28.0).bord(ENCRE),
                true,
            ) {
                self.configs.fige = None;
            }
            let s = if vu {
                style(VERT, BLANC, 28.0).jauge(VERT_NUIT)
            } else {
                style(Color32::from_rgb(0xD9, 0xA0, 0x28), ENCRE, 28.0)
            };
            if t.tenir(
                "Enregistrer 3 s",
                r(260.0, 352.0, 516.0, 104.0),
                "Enregistrer",
                if vu { "Maintenir 3 secondes" } else { "Cochez d’abord la ligne" },
                s,
                3.0,
                vu,
            ) {
                self.configs.fige = None;
                let r =
                    configs::enregistrer(&configs::dossier(), &c, &Local::now().format("%Y-%m-%dT%H:%M").to_string());
                let dit = match r {
                    Ok(Resultat::Enregistree(n)) => format!("Version {n} enregistrée."),
                    Ok(Resultat::DejaLa) => "Cette configuration est déjà enregistrée.".into(),
                    Err(_) => "La configuration n’a pas été enregistrée.".into(),
                };
                if let Ok(v) = configs::versions(&configs::dossier()) {
                    self.configs.versions = v;
                }
                (self.configs.vue, self.configs.page) = (0, 0);
                self.dire(dit);
            }
            return;
        }
        self.entete(t, "Configurations");
        let act = App::config_actuelle(e);
        let modif = match (&act, &der) {
            (Some(a), Some(d)) => ecarts(&d.config, a),
            _ => vec![],
        };
        let n = self.configs.versions.len();
        let pages = n.div_ceil(3).max(1);
        let etat = if act.is_none() {
            "Machine occupée".into()
        } else if der.is_none() {
            "À enregistrer".into()
        } else if modif.is_empty() {
            "Enregistrée".into()
        } else {
            "Modifiée".to_string()
        };
        let mut lignes = vec![(0, "Actuelle".to_string(), etat)];
        lignes.extend(
            self.configs
                .versions
                .iter()
                .rev()
                .skip(self.configs.page * 3)
                .take(3)
                .map(|v| (v.numero, format!("Version {}", v.numero), quand(&v.date))),
        );
        for (i, (num, a, b)) in lignes.into_iter().enumerate() {
            let q = r(24.0, 92.0 + 78.0 * i as f32, 232.0, 70.0);
            let choisi = self.configs.vue == num;
            let (oui, _) = t.touche(&a, q, true);
            t.aplat(q, if choisi { BLEU } else { BLANC }, 11);
            t.ligne(38.0, q.top() + 23.0, GAUCHE, &a, P::Gras, 22.0, if choisi { BLANC } else { ENCRE }, 210.0);
            t.ligne(38.0, q.top() + 49.0, GAUCHE, &b, P::Moyen, 18.0, if choisi { BLANC } else { GRIS }, 214.0);
            if oui {
                self.configs.vue = num;
            }
        }
        if pages > 1 {
            for (nom, x, d, ok) in [
                ("Récentes", 24.0, -1isize, self.configs.page > 0),
                ("Anciennes", 144.0, 1, self.configs.page + 1 < pages),
            ] {
                if t.bouton(
                    nom,
                    r(x, 404.0, 112.0, 52.0),
                    nom,
                    if ok { style(ENCRE, BLANC, 19.0) } else { style(ETEINT, GRIS, 19.0) },
                    ok,
                ) {
                    self.configs.page = (self.configs.page as isize + d) as usize;
                }
            }
        }
        t.aplat(r(272.0, 92.0, 504.0, 364.0), BLEU, 14);
        let doux = Color32::from_rgb(0xC5, 0xD8, 0xEC);
        let (x, l) = (292.0, 464.0);
        if let Some(v) = self.configs.versions.iter().find(|v| v.numero == self.configs.vue) {
            t.ligne(x, 124.0, GAUCHE, &format!("Version {}", v.numero), P::Gras, 30.0, BLANC, l);
            let d = act.as_ref().map(|a| ecarts(a, &v.config));
            let s = match &d {
                None => "La machine doit être au repos pour comparer.",
                Some(d) if d.is_empty() => "Identique à la config actuelle",
                _ => "La remettre changerait\u{a0}:",
            };
            t.ligne(x, 158.0, GAUCHE, s, P::Demi, 21.0, BLANC, l);
            let d = d.unwrap_or_default();
            Self::tableau(t, x, 180.0, l, &d, 4, BLANC, doux);
            let zero = if d.iter().any(|x| x[0].starts_with("Zéro")) {
                " Le zéro de la pièce, lui, se refait à la main."
            } else {
                ""
            };
            let aide = format!("Pour la remettre, dans gSender\u{a0}: Config, Import, puis le fichier {} du dossier configurations-cnc.{zero}", v.fichier);
            let h = t.hauteur(l, &aide, P::Moyen, 19.0, 25.0);
            t.texte(x, 444.0 - h, l, &aide, P::Moyen, 19.0, 25.0, BLANC);
        } else {
            t.ligne(x, 124.0, GAUCHE, "Config actuelle", P::Gras, 30.0, BLANC, l);
            let s = match (&act, &der) {
                (None, _) => "La machine doit être au repos.".into(),
                (_, None) => "Pas encore enregistrée.".into(),
                (_, Some(d)) if modif.is_empty() => format!("Identique à la version {}", d.numero),
                (_, Some(d)) => format!("{} depuis la version {}", compte(modif.len()), d.numero),
            };
            t.ligne(x, 158.0, GAUCHE, &s, P::Demi, 21.0, BLANC, l);
            Self::tableau(t, x, 182.0, l, &modif, 4, BLANC, doux);
            let ok = act.is_some() && (der.is_none() || !modif.is_empty());
            if t.bouton("Enregistrer", r(x, 354.0, l, 84.0), "Enregistrer", eteint(style(BLANC, ENCRE, 30.0), ok), ok) {
                self.configs.fige = act.map(|a| (a, false));
                self.faire(Commande::EffacerAvis);
            }
        }
    }
}
