//! La fenêtre du jumeau numérique (`ecran-cnc --jumeau`) : la fausse CNC en 3D, et tout ce qu'on peut lui faire
//! avec les mains. Elle ne commande rien à la place de l'écran : elle regarde et change le monde physique du
//! jumeau (interrupteur, câble, capteurs, cale, pince, pièce), comme on le ferait debout devant la machine.

use super::base::*;
use crate::trois_d::{Atelier, PieceVue, VueJumeau};
use ecran_cnc_coeur::jumeau::grbl::Mode;
use ecran_cnc_coeur::jumeau::monde::{Gravite, Piece};
use ecran_cnc_coeur::jumeau::{Jumeau, Partage};
use eframe::egui::{self, pos2, vec2, Rect, RichText, Sense, Ui, UiBuilder, ViewportBuilder, ViewportId};
use std::time::{Duration, Instant};

/// La fenêtre ne change pas de taille : la vue 3D garde ainsi une seule image en mémoire.
const TAILLE: [f32; 2] = [1060.0, 690.0];
const PANNEAU: f32 = 330.0;
const BAS: f32 = 190.0;
const VUE: (f32, f32, f32) = (0.62, 0.42, 1250.0);

pub struct Fenetre {
    j: Partage,
    atelier: Option<Atelier>,
    /// Tour de la vue, hauteur de l'œil et distance.
    vue: (f32, f32, f32),
    sur_la_fraise: bool,
    /// Angle de la broche, pour la voir tourner.
    tour: f32,
    cable: bool,
    image: Instant,
}

impl Fenetre {
    pub fn neuve(j: Partage, atelier: Option<Atelier>) -> Self {
        Fenetre { j, atelier, vue: VUE, sur_la_fraise: false, tour: 0.0, cable: false, image: Instant::now() }
    }

    pub fn montrer(&mut self, ctx: &egui::Context, f: &mut eframe::Frame) {
        let fenetre = ViewportBuilder::default()
            .with_app_id(super::icone::APP_JUMEAU)
            .with_title("Jumeau · la fausse CNC")
            .with_icon(super::icone::jumeau())
            .with_inner_size(TAILLE)
            .with_resizable(false);
        ctx.show_viewport_immediate(ViewportId::from_hash_of("jumeau"), fenetre, |ui, _| {
            let j = self.j.clone();
            let mut j = j.lock().unwrap_or_else(|e| e.into_inner());
            self.dessiner(ui, f, &mut j);
        });
    }

    fn dessiner(&mut self, ui: &mut Ui, f: &mut eframe::Frame, j: &mut Jumeau) {
        let tout = ui.max_rect();
        ui.painter().rect_filled(tout, 0, FOND);
        let s = ui.style_mut();
        s.spacing.item_spacing = vec2(8.0, 7.0);
        s.spacing.button_padding = vec2(10.0, 6.0);
        s.spacing.icon_width = 20.0;
        for p in s.text_styles.values_mut() {
            p.size = 16.0;
        }
        let dt = std::mem::replace(&mut self.image, Instant::now()).elapsed().as_secs_f32().min(0.1);
        if j.monde.broche > 1.0 && !j.fige {
            // ralentie : à 12 000 tr/min, on ne verrait rien tourner
            self.tour = (self.tour + dt * (j.monde.broche as f32 / 12000.0) * 14.0) % std::f32::consts::TAU;
            ui.ctx().request_repaint_after(Duration::from_millis(33));
        }
        let droite = Rect::from_min_max(pos2(tout.max.x - PANNEAU, tout.min.y), tout.max);
        let vue = Rect::from_min_max(tout.min, pos2(droite.min.x, tout.max.y - BAS));
        let bas = Rect::from_min_max(pos2(tout.min.x, vue.max.y), pos2(droite.min.x, tout.max.y));
        self.vue_3d(ui, f, j, vue);
        ui.scope_builder(UiBuilder::new().max_rect(bas.shrink(10.0)), |ui| self.journal(ui, j));
        ui.painter().rect_filled(droite, 0, BLANC);
        ui.scope_builder(UiBuilder::new().max_rect(droite.shrink(14.0)), |ui| {
            egui::ScrollArea::vertical().id_salt("panneau").auto_shrink(false).show(ui, |ui| self.panneau(ui, j));
        });
    }

    fn vue_3d(&mut self, ui: &mut Ui, f: &mut eframe::Frame, j: &Jumeau, q: Rect) {
        let r = ui.interact(q, ui.scope_id().with("vue 3D"), Sense::drag());
        if r.dragged() {
            let d = r.drag_delta();
            self.vue.0 -= d.x * 0.008;
            self.vue.1 = (self.vue.1 + d.y * 0.006).clamp(0.05, 1.45);
        }
        if r.hovered() {
            let (molette, pince) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
            self.vue.2 = (self.vue.2 * (1.0 - molette * 0.002) / pince).clamp(200.0, 2600.0);
        }
        let m = &j.monde;
        let Some(a) = &mut self.atelier else {
            ui.painter().text(
                q.center(),
                egui::Align2::CENTER_CENTER,
                "Vue 3D indisponible sur cet ordinateur.",
                police(P::Demi, 20.0),
                ENCRE,
            );
            return;
        };
        let ppp = ui.ctx().pixels_per_point();
        let taille = [(q.width() * ppp).round() as i32, (q.height() * ppp).round() as i32];
        let piece = m.piece.as_ref().map(|p| PieceVue {
            version: p.version,
            coin: [p.coin[0] as f32, p.coin[1] as f32],
            case: p.case() as f32,
            nx: p.nx,
            ny: p.ny,
            hauteurs: &p.hauteurs,
        });
        let v = VueJumeau {
            q: m.q.map(|v| v as f32),
            angle: self.vue.0,
            pente: self.vue.1,
            recul: self.vue.2,
            sur_la_fraise: self.sur_la_fraise,
            cale: m.cale.then(|| m.sol() as f32),
            pince: m.pince,
            tour: self.tour,
            piece,
        };
        let t = a.jumeau(f, &v, taille);
        // OpenGL range ses lignes de bas en haut
        ui.painter().image(t, q, Rect::from_min_max(pos2(0.0, 1.0), pos2(1.0, 0.0)), BLANC);
        let (texte, c) = match (&j.carte, m.usb) {
            (None, _) if m.urgence => ("Arrêt d’urgence enfoncé : la CNC n’a plus de courant".to_string(), ROUGE),
            (None, _) => ("CNC éteinte".to_string(), GRIS),
            (Some(_), false) => ("Câble USB débranché".to_string(), ROUGE),
            (Some(c), true) => (format!("Carte : {}", nom_du_mode(c.mode)), ENCRE),
        };
        let p = ui.painter();
        let g = p.layout_no_wrap(texte, police(P::Demi, 17.0), BLANC);
        let cadre = Rect::from_min_size(q.min + vec2(12.0, 12.0), g.size() + vec2(20.0, 10.0));
        p.rect_filled(cadre, 8, c);
        p.galley(cadre.min + vec2(10.0, 5.0), g, BLANC);
        let aide = "Glisser : tourner autour · Molette : approcher";
        p.text(pos2(q.max.x - 12.0, q.max.y - 10.0), egui::Align2::RIGHT_BOTTOM, aide, police(P::Moyen, 14.0), GRIS);
    }

    fn journal(&mut self, ui: &mut Ui, j: &mut Jumeau) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.cable, false, "Ce qui arrive à la machine");
            ui.selectable_value(&mut self.cable, true, "Ce qui passe sur le câble USB");
            if !self.cable && ui.button("Effacer").clicked() {
                j.monde.journal.clear();
            }
        });
        let heure = |t: f64| format!("{:>4}:{:04.1}", (t / 60.0) as u32, t % 60.0);
        egui::ScrollArea::vertical().id_salt(self.cable).auto_shrink(false).stick_to_bottom(true).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            if self.cable {
                for (t, vers, l) in j.console.iter().skip(j.console.len().saturating_sub(150)) {
                    let (signe, c) = if *vers { ("envoyé", BLEU) } else { ("reçu  ", ENCRE) };
                    ui.label(RichText::new(format!("{}  {signe}  {l}", heure(*t))).color(c).size(14.0));
                }
            } else if j.monde.journal.is_empty() {
                ui.label(RichText::new("Rien à signaler : ni choc, ni casse, ni pas perdus.").color(GRIS));
            } else {
                for (t, g, l) in &j.monde.journal {
                    let c = match g {
                        Gravite::Info => GRIS,
                        Gravite::Attention => ENCRE,
                        Gravite::Casse => ROUGE_TEXTE,
                    };
                    ui.label(RichText::new(format!("{}  {l}", heure(*t))).color(c).size(15.0));
                }
            }
        });
    }

    fn panneau(&mut self, ui: &mut Ui, j: &mut Jumeau) {
        let titre = |ui: &mut Ui, t: &str| {
            ui.add_space(6.0);
            ui.label(RichText::new(t).font(police(P::Gras, 17.0)).color(BLEU));
        };
        let note = |ui: &mut Ui, t: &str| {
            ui.label(RichText::new(t).color(GRIS).size(14.0));
        };
        ui.label(RichText::new("Fausse CNC").font(police(P::Gras, 22.0)).color(ENCRE));
        note(ui, "Rien ici ne touche une vraie machine.");

        titre(ui, "Courant et câble");
        {
            let m = &mut j.monde;
            ui.checkbox(&mut m.interrupteur, "Interrupteur de la CNC");
            ui.checkbox(&mut m.urgence, "Arrêt d’urgence enfoncé");
            ui.checkbox(&mut m.usb, "Câble USB branché");
        }

        titre(ui, "Temps");
        ui.horizontal(|ui| {
            ui.toggle_value(&mut j.fige, "Figer");
            for a in [1.0, 2.0, 5.0, 10.0] {
                ui.selectable_value(&mut j.allure, a, format!("×{a}"));
            }
        });
        if j.fige {
            note(ui, "Temps figé : l’écran croira que la CNC ne répond plus.");
        }

        let m = &mut j.monde;
        titre(ui, "Capteurs de fin de course");
        ui.horizontal(|ui| {
            for (i, n) in ["Appuyer X", "Appuyer Y", "Appuyer Z"].iter().enumerate() {
                m.doigt[i] = ui.button(*n).is_pointer_button_down_on();
            }
        });
        ui.checkbox(&mut m.capteurs_opposes, "Capteurs aussi à l’opposé du Home");

        titre(ui, "Palpeur");
        ui.checkbox(&mut m.cale, "Cale posée sous la fraise");
        ui.checkbox(&mut m.pince, "Pince sur la fraise");
        m.cale_a_la_main = ui.button("Toucher la fraise avec la cale").is_pointer_button_down_on();
        let (c, t) = if m.contact() { (VERT, "Contact fermé") } else { (GRIS, "Contact ouvert") };
        ui.label(RichText::new(t).color(c));

        titre(ui, "Pièce et fraise");
        ui.horizontal(|ui| {
            for e in [6.0, 12.0, 18.0] {
                if ui.button(format!("Bois {e} mm")).clicked() {
                    m.piece = Some(Piece::neuve([70.0, -140.0], [120.0, 80.0, e]));
                }
            }
        });
        ui.horizontal(|ui| {
            if ui.add_enabled(m.piece.is_some(), egui::Button::new("Retirer la pièce")).clicked() {
                m.piece = None;
            }
            if m.fraise_cassee && ui.button(RichText::new("Changer la fraise cassée").color(ROUGE_TEXTE)).clicked() {
                m.fraise_cassee = false;
            }
        });
        if let Some(p) = &m.piece {
            note(ui, &format!("Copeaux enlevés : {:.1} cm³", p.copeaux() / 1000.0));
        }

        titre(ui, "Pousser un axe à la main");
        let eteinte = !m.sous_tension();
        ui.horizontal_wrapped(|ui| {
            for (i, n) in ["X", "Y", "Z"].iter().enumerate() {
                for (signe, d) in [("−", -10.0), ("+", 10.0)] {
                    if ui.add_enabled(eteinte, egui::Button::new(format!("{n} {signe}10"))).clicked() {
                        m.pousser(i, d);
                    }
                }
            }
        });
        if !eteinte {
            note(ui, "Sous tension, les moteurs tiennent les axes : coupez le courant.");
        }

        titre(ui, "Ce que la carte croit");
        let m = &j.monde;
        let trois = |v: [f64; 3]| format!("X {:7.1}   Y {:7.1}   Z {:7.1}", v[0], v[1], v[2]);
        match &j.carte {
            Some(c) => ui.label(format!("Carte   {}", trois(c.mpos))),
            None => ui.label("Carte   éteinte"),
        };
        ui.label(format!("Vraie   {}", trois(m.q)));
        let ecart = j.carte.as_ref().map(|c| [0, 1, 2].map(|i| c.mpos[i] - m.q[i]));
        match ecart {
            Some(e) if e.iter().any(|v| v.abs() > 0.05) => {
                ui.label(RichText::new(format!("Écart   {}", trois(e))).color(ROUGE_TEXTE));
                note(ui, "La carte se trompe sur la position : seul un Home la recale.");
            }
            _ => {}
        }
        ui.label(format!("Broche  {:.0} tr/min", m.broche));

        titre(ui, "Vue");
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.sur_la_fraise, "Suivre la fraise");
            if ui.button("Vue d’ensemble").clicked() {
                (self.vue, self.sur_la_fraise) = (VUE, false);
            }
        });

        titre(ui, "Mémoire de la carte");
        if ui.button("Remettre les réglages d’origine").clicked() {
            j.reglages_usine();
        }
        note(ui, "Réglages relevés sur la vraie CNC le 25/12/2026 ; zéro de la pièce remis sur le coin du bois.");
        ui.add_space(10.0);
    }
}

fn nom_du_mode(m: Mode) -> &'static str {
    match m {
        Mode::Idle => "au repos",
        Mode::Run => "en mouvement",
        Mode::Hold => "en pause",
        Mode::Jog => "déplacement à la main",
        Mode::Alarm => "en alarme",
        Mode::Home => "cherche son Home",
        Mode::Sleep => "en sommeil",
    }
}
