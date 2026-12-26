//! Couleurs, textes et boutons. Tout est placé sur un écran de 800 x 480.

use eframe::egui::{
    self, pos2, vec2, Align2, Color32, CornerRadius, FontFamily, FontId, Id, Rect, Sense, Shape, Stroke, StrokeKind, Ui,
};
use std::sync::Arc;

const fn c(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}
pub const FOND: Color32 = c(0xE3E8ED);
pub const ENCRE: Color32 = c(0x16202B);
pub const GRIS: Color32 = c(0x45525F);
pub const BLANC: Color32 = Color32::WHITE;
pub const BLEU: Color32 = c(0x1B4F8A);
pub const BLEU_NUIT: Color32 = c(0x123E70);
pub const BLEU_PALE: Color32 = c(0x9CC9F5);
pub const VERT: Color32 = c(0x075E4B);
pub const VERT_NUIT: Color32 = c(0x04382D);
pub const JAUNE: Color32 = c(0xFFB81C);
pub const ROUGE: Color32 = c(0xB5121B);
pub const ROUGE_TEXTE: Color32 = c(0xA80F17);
pub const ROUGE_PALE: Color32 = c(0xF7C4C7);
pub const ETEINT: Color32 = c(0xC5CED6);
pub const TRAIT: Color32 = c(0x6B7885);

/// Durée d'appui des boutons qui font bouger la machine, en secondes.
pub const TENIR: f64 = 0.8;

#[derive(Clone, Copy)]
pub enum P {
    Moyen,
    Demi,
    Gras,
    /// Barlow Condensed, pour les grands chiffres.
    Etroit,
    EtroitGras,
}
impl P {
    fn nom(self) -> &'static str {
        ["b5", "b6", "b7", "e6", "e7"][self as usize]
    }
}
pub fn police(p: P, taille: f32) -> FontId {
    FontId::new(taille, FontFamily::Name(p.nom().into()))
}
pub fn installer_polices(ctx: &egui::Context) {
    let mut f = egui::FontDefinitions::empty();
    let l: [(P, &[u8]); 5] = [
        (P::Moyen, include_bytes!("../../polices/barlow-500.ttf")),
        (P::Demi, include_bytes!("../../polices/barlow-600.ttf")),
        (P::Gras, include_bytes!("../../polices/barlow-700.ttf")),
        (P::Etroit, include_bytes!("../../polices/barlow-condensed-600.ttf")),
        (P::EtroitGras, include_bytes!("../../polices/barlow-condensed-700.ttf")),
    ];
    for (p, o) in l {
        f.font_data.insert(p.nom().into(), Arc::new(egui::FontData::from_static(o)));
        f.families.insert(FontFamily::Name(p.nom().into()), vec![p.nom().into()]);
    }
    f.families.insert(FontFamily::Proportional, vec!["b5".into()]);
    f.families.insert(FontFamily::Monospace, vec!["b5".into()]);
    ctx.set_fonts(f);
}

#[derive(Clone, Copy)]
pub struct Style {
    pub fond: Color32,
    pub texte: Color32,
    pub bord: Option<Color32>,
    pub jauge: Color32,
    pub taille: f32,
}
pub const fn style(fond: Color32, texte: Color32, taille: f32) -> Style {
    Style { fond, texte, bord: None, jauge: BLEU_PALE, taille }
}
impl Style {
    pub const fn bord(mut self, c: Color32) -> Self {
        self.bord = Some(c);
        self
    }
    pub const fn jauge(mut self, c: Color32) -> Self {
        self.jauge = c;
        self
    }
}

pub fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}

/// Un écran en train d'être dessiné.
pub struct Toile<'a> {
    pub ui: &'a mut Ui,
    /// Coin haut gauche de l'écran de 800 x 480 dans la fenêtre.
    pub o: egui::Vec2,
}

impl Toile<'_> {
    pub fn aplat(&self, q: Rect, c: Color32, rayon: u8) {
        self.ui.painter().rect_filled(q.translate(self.o), CornerRadius::same(rayon), c);
    }
    pub fn cadre(&self, q: Rect, c: Color32, e: f32, rayon: u8) {
        self.ui.painter().rect_stroke(
            q.translate(self.o),
            CornerRadius::same(rayon),
            Stroke::new(e, c),
            StrokeKind::Inside,
        );
    }
    pub fn forme(&self, s: Shape) {
        let mut s = s;
        s.translate(self.o);
        self.ui.painter().add(s);
    }
    pub fn image(&self, t: egui::TextureId, q: Rect) {
        // OpenGL range ses lignes de bas en haut
        self.ui.painter().image(t, q.translate(self.o), Rect::from_min_max(pos2(0.0, 1.0), pos2(1.0, 0.0)), BLANC);
    }
    /// Image aux coins arrondis sur un fond.
    pub fn vignette(&self, t: egui::TextureId, q: Rect, fond: Color32) {
        self.aplat(q, fond, 12);
        let mut s = egui::epaint::RectShape::filled(q.translate(self.o), CornerRadius::same(12), BLANC);
        s = s.with_texture(t, Rect::from_min_max(pos2(0.0, 1.0), pos2(1.0, 0.0)));
        self.ui.painter().add(s);
    }

    /// Une ligne, placée par son point d'ancrage. Trop longue, elle est coupée par « … » à `max`.
    #[allow(clippy::too_many_arguments)]
    pub fn ligne(&self, x: f32, y: f32, a: Align2, t: &str, p: P, taille: f32, c: Color32, max: f32) -> f32 {
        let mut j = egui::text::LayoutJob::simple(t.into(), police(p, taille), c, max);
        j.wrap.max_rows = 1;
        j.wrap.break_anywhere = true;
        let g = self.ui.painter().layout_job(j);
        let q = a.anchor_size(pos2(x, y) + self.o, g.size());
        let l = g.size().x;
        self.ui.painter().galley(q.min, g, c);
        l
    }
    /// Un paragraphe ; rend sa hauteur.
    #[allow(clippy::too_many_arguments)]
    pub fn texte(&self, x: f32, y: f32, l: f32, t: &str, p: P, taille: f32, interligne: f32, c: Color32) -> f32 {
        let mut j = egui::text::LayoutJob::default();
        j.wrap.max_width = l;
        j.append(
            t,
            0.0,
            egui::TextFormat {
                font_id: police(p, taille),
                color: c,
                line_height: Some(interligne),
                ..Default::default()
            },
        );
        let g = self.ui.painter().layout_job(j);
        let h = g.size().y;
        self.ui.painter().galley(pos2(x, y) + self.o, g, c);
        h
    }
    pub fn hauteur(&self, l: f32, t: &str, p: P, taille: f32, interligne: f32) -> f32 {
        let mut j = egui::text::LayoutJob::default();
        j.wrap.max_width = l;
        j.append(
            t,
            0.0,
            egui::TextFormat { font_id: police(p, taille), line_height: Some(interligne), ..Default::default() },
        );
        self.ui.painter().layout_job(j).size().y
    }
    pub fn titre(&self, x: f32, y: f32, t: &str, taille: f32, c: Color32) {
        super::essai::titre(t);
        self.ligne(x, y, Align2::LEFT_TOP, t, P::Gras, taille, c, 760.0);
    }

    fn zone(&mut self, id: &str, q: Rect, actif: bool) -> egui::Response {
        let r = self.ui.interact(
            q.translate(self.o),
            Id::unique(id),
            if actif { Sense::click_and_drag() } else { Sense::hover() },
        );
        super::essai::bouton(id, r.rect, actif);
        r
    }
    /// Zone sensible sans dessin : vrai au relâcher.
    pub fn touche(&mut self, id: &str, q: Rect, actif: bool) -> (bool, bool) {
        let r = self.zone(id, q, actif);
        // la dernière position connue : un doigt levé n'en a plus
        let dedans =
            self.ui.input(|i| i.pointer.interact_pos().or(i.pointer.latest_pos())).is_none_or(|p| r.rect.contains(p));
        let relache = self.ui.input(|i| i.pointer.any_released());
        let suivi = Id::unique((id, "enfonce"));
        let tenu = r.is_pointer_button_down_on();
        let etait = self.ui.data(|d| d.get_temp::<bool>(suivi)).unwrap_or(false);
        self.ui.data_mut(|d| d.insert_temp(suivi, tenu));
        // un appui bref peut commencer et finir dans la même image ; un appui long ou qui glisse un peu compte aussi
        (actif && (r.clicked() || (etait && relache && dedans)), tenu && dedans)
    }
    /// L'endroit de l'appui, dès l'appui et une seule fois, même si le doigt tremble au bord ; puis celui du doigt tenu.
    pub fn appui_ou(&mut self, id: &str, q: Rect) -> (Option<egui::Pos2>, Option<egui::Pos2>) {
        let r = self.zone(id, q, true);
        let cle = Id::unique((id, "parti"));
        let (ou, appuye) = self.ui.input(|i| {
            (i.pointer.press_origin().or(i.pointer.interact_pos()).or(i.pointer.latest_pos()), i.pointer.any_down())
        });
        let ou = ou.map(|p| p - self.o);
        let tenu = r.is_pointer_button_down_on();
        let deja = self.ui.data(|d| d.get_temp::<bool>(cle)).unwrap_or(false);
        self.ui.data_mut(|d| d.insert_temp(cle, tenu || (deja && appuye)));
        // un appui très bref commence et finit dans la même image
        (ou.filter(|_| !deja && (tenu || r.clicked())), ou.filter(|_| tenu))
    }
    pub fn appui(&mut self, id: &str, q: Rect) -> (bool, bool) {
        let (parti, tenu) = self.appui_ou(id, q);
        (parti.is_some(), tenu.is_some())
    }
    pub fn bouton(&mut self, id: &str, q: Rect, t: &str, s: Style, actif: bool) -> bool {
        let (oui, tenu) = self.touche(id, q, actif);
        self.fond_bouton(q, s, tenu);
        self.libelle(q, t, None, s);
        oui
    }
    fn fond_bouton(&self, q: Rect, s: Style, tenu: bool) {
        let f = if tenu {
            s.fond.lerp_to_gamma(if s.fond.intensity() > 0.5 { ENCRE } else { BLANC }, 0.14)
        } else {
            s.fond
        };
        self.aplat(q, f, 11);
        if let Some(b) = s.bord {
            self.cadre(q, b, 3.0, 11);
        }
    }
    pub fn libelle(&self, q: Rect, t: &str, aide: Option<&str>, s: Style) {
        let m = q.center();
        let n = t.lines().count() as f32;
        let bas = if aide.is_some() { 13.0 } else { 0.0 };
        for (i, l) in t.lines().enumerate() {
            self.ligne(
                m.x,
                m.y - bas + (i as f32 - (n - 1.0) / 2.0) * s.taille * 1.15,
                Align2::CENTER_CENTER,
                l,
                P::Gras,
                s.taille,
                s.texte,
                q.width() - 12.0,
            );
        }
        if let Some(a) = aide {
            self.ligne(
                m.x,
                m.y + s.taille * 0.62 + 2.0,
                Align2::CENTER_CENTER,
                a,
                P::Moyen,
                20.0,
                s.texte,
                q.width() - 12.0,
            );
        }
    }
    /// Vrai une seule fois, quand le doigt est resté `duree` secondes sur le bouton.
    pub fn appui_long(&mut self, id: &str, q: Rect, s: Style, duree: f64, actif: bool) -> bool {
        let r = self.zone(id, q, actif);
        let cle = Id::unique((id, "depuis"));
        let dessus = self.ui.input(|i| i.pointer.interact_pos()).is_some_and(|p| r.rect.contains(p));
        let maintenant = self.ui.input(|i| i.time);
        let mut declenche = false;
        self.fond_bouton(q, s, false);
        if actif && dessus && r.is_pointer_button_down_on() {
            // une valeur négative : déjà déclenché, ou doigt sorti ; il faut relâcher
            let depuis = self.ui.data_mut(|d| *d.get_temp_mut_or(cle, maintenant));
            if depuis >= 0.0 {
                let k = ((maintenant - depuis) / duree).min(1.0) as f32;
                let mut j = q;
                j.set_width(q.width() * k);
                let coupe = self.ui.painter().with_clip_rect(j.translate(self.o));
                coupe.rect_filled(q.translate(self.o), CornerRadius::same(11), s.jauge);
                if let Some(b) = s.bord {
                    self.cadre(q, b, 3.0, 11);
                }
                declenche = k >= 1.0;
                if declenche {
                    self.ui.data_mut(|d| d.insert_temp(cle, -1.0));
                }
                self.ui.ctx().request_repaint();
            }
        } else if r.is_pointer_button_down_on() {
            self.ui.data_mut(|d| d.insert_temp(cle, -1.0));
        } else {
            self.ui.data_mut(|d| d.remove::<f64>(cle));
        }
        declenche
    }
    #[allow(clippy::too_many_arguments)]
    pub fn tenir(&mut self, id: &str, q: Rect, t: &str, aide: &str, s: Style, duree: f64, actif: bool) -> bool {
        let oui = self.appui_long(id, q, s, duree, actif);
        self.libelle(q, t, Some(aide), s);
        oui
    }
    /// Pastille d'étape, cochée ou vide.
    pub fn rond(&self, x: f32, y: f32, fait: bool, c: Color32) {
        let m = pos2(x, y) + self.o;
        let p = self.ui.painter();
        if fait {
            p.circle_filled(m, 13.5, VERT);
            p.line(vec![m + vec2(-6.0, 0.5), m + vec2(-1.7, 4.8), m + vec2(6.2, -4.8)], Stroke::new(3.0, BLANC));
        } else {
            p.circle_stroke(m, 12.0, Stroke::new(2.6, c));
        }
    }
}
