//! Le petit bouton laissé sur le bureau du Pi quand on quitte l'écran : un appui, et il revient.

use super::base::*;
use super::essai;
use ecran_cnc_coeur::maj;
use eframe::egui::{self, pos2, vec2, Rect};

pub const TAILLE: [f32; 2] = [236.0, 64.0];
/// Repris par la règle de fenêtre d'installer.sh, qui le place en bas à droite, au-dessus du reste.
pub const TITRE: &str = "Rouvrir l’écran CNC";

pub struct Bouton;

impl Bouton {
    pub fn new(cc: &eframe::CreationContext) -> Self {
        installer_polices(&cc.egui_ctx);
        cc.egui_ctx.set_theme(egui::Theme::Light);
        essai::demarrer(&cc.egui_ctx);
        Bouton
    }
}
impl eframe::App for Bouton {
    fn raw_input_hook(&mut self, _: &egui::Context, i: &mut egui::RawInput) {
        essai::entrees(i);
    }
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        essai::titre("Bureau");
        let q = Rect::from_min_size(pos2(0.0, 0.0), ui.ctx().content_rect().size());
        let mut t = Toile { ui, o: vec2(0.0, 0.0) };
        t.aplat(q, BLANC, 0);
        if t.bouton("Rouvrir", q.shrink(4.0), "Ouvrir l’écran CNC", style(BLEU, BLANC, 23.0), true) {
            maj::rouvrir();
        }
    }
}
