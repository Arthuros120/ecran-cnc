//! L'application : quel écran montrer, la veille et les mises à jour automatiques.

mod base;
pub mod bouton;
mod enseigne;
mod essai;
pub mod icone;
mod jumeau;
mod limites;
mod vues;

use crate::trois_d::{Atelier, Clip};
use base::*;
use ecran_cnc_coeur::configs::{self, Config, Version};
use ecran_cnc_coeur::etat::{Etat, Reglages};
use ecran_cnc_coeur::fichiers::Explorateur;
use ecran_cnc_coeur::jumeau::Partage;
use ecran_cnc_coeur::maj::{Maj, Suivi, REDEMARRER};
use ecran_cnc_coeur::reglages::Parametres;
use ecran_cnc_coeur::{Coeur, Commande, Reveil};
use eframe::egui::{self, Align2, Rect, TextureId};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq)]
pub enum Page {
    Accueil,
    Preparer,
    /// Vrai : pour poser le zéro X et Y.
    Deplacer(bool),
    Configs,
    Fichiers,
    Telephone,
    Parametres,
    Limites,
    Journal,
}

#[derive(Default)]
struct VueConfigs {
    versions: Vec<Version>,
    /// 0 : la configuration actuelle.
    vue: u32,
    page: usize,
    fige: Option<(Config, bool)>,
}

pub struct App {
    /// Le cœur : l'état se lit, les actions se demandent. Rien d'autre ne passe.
    coeur: Coeur,
    reveil: Reveil,
    p: Parametres,
    maj: Maj,
    atelier: Option<Atelier>,
    page: Page,
    retour: Page,
    configs: VueConfigs,
    fichiers: Explorateur,
    page_fichiers: usize,
    page_journal: usize,
    journal_tel: bool,
    /// La page du journal pour un téléphone, ouverte seulement pendant que son QR code est affiché.
    service_journal: Option<ecran_cnc_coeur::journal::Service>,
    liste_demandee: Option<Instant>,
    autres_ports: bool,
    pas: f64,
    camera: bool,
    touche: Instant,
    veille: Option<Instant>,
    debut: Instant,
    recherche: Option<Instant>,
    confirme: bool,
    kiosque: bool,
    avant_usinage: bool,
    enseigne: Option<enseigne::Enseigne>,
    /// La fenêtre de la fausse CNC, avec `--jumeau`.
    jumeau: Option<jumeau::Fenetre>,
}

const CHERCHER_MAJ: Duration = Duration::from_secs(6 * 3600);

impl App {
    pub fn new(cc: &eframe::CreationContext, demo: bool, kiosque: bool, jumeau: Option<Partage>) -> Self {
        let ctx = &cc.egui_ctx;
        installer_polices(ctx);
        ctx.set_theme(egui::Theme::Light);
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        essai::demarrer(ctx);
        let p = Parametres::lire();
        if let Some(d) = &p.depot {
            ecran_cnc_coeur::maj::choisir_depot(d.clone());
        }
        let reveil = {
            let ctx = ctx.clone();
            Reveil::new(
                move |delai| if delai.is_zero() { ctx.request_repaint() } else { ctx.request_repaint_after(delai) },
            )
        };
        let nouvel_atelier =
            || cc.gl.clone().and_then(|gl| Atelier::new(gl).map_err(|e| eprintln!("3D indisponible : {e}")).ok());
        let coeur = match &jumeau {
            // ni réseau ni port série : le cœur ne parle qu'à la fausse machine
            Some(j) => {
                let j = j.clone();
                Coeur::simule(reveil.clone(), move |prise| ecran_cnc_coeur::jumeau::tourner(j, prise))
            }
            None if demo => Coeur::demo(reveil.clone()),
            None => Coeur::ouvrir(p.gsender.clone(), reveil.clone()),
        };
        // le jumeau imite une machine précise, avec sa cale de 1,6 mm : il garde les valeurs par défaut
        if jumeau.is_none() {
            coeur.regler(p.machine);
        }
        let enseigne = enseigne::Enseigne::neuve(p.enseigne.clone());
        App {
            coeur,
            // sa propre copie de la 3D : les deux fenêtres ne montrent pas la même scène
            jumeau: jumeau.map(|j| jumeau::Fenetre::neuve(j, nouvel_atelier())),
            p,
            maj: Maj::new(reveil.clone()),
            reveil,
            atelier: nouvel_atelier(),
            page: Page::Accueil,
            retour: Page::Accueil,
            configs: VueConfigs::default(),
            fichiers: Explorateur::default(),
            page_fichiers: 0,
            page_journal: 0,
            journal_tel: false,
            service_journal: None,
            liste_demandee: None,
            autres_ports: false,
            pas: 1.0,
            camera: false,
            touche: Instant::now(),
            veille: None,
            debut: Instant::now(),
            recherche: None,
            confirme: false,
            kiosque,
            avant_usinage: false,
            enseigne,
        }
    }

    fn aller(&mut self, p: Page) {
        self.retour = self.page;
        self.page = p;
        if p == Page::Fichiers {
            (self.fichiers, self.page_fichiers) = Default::default();
        }
        if p == Page::Configs {
            match configs::versions(&configs::dossier()) {
                Ok(versions) => self.configs = VueConfigs { versions, ..Default::default() },
                Err(_) => {
                    self.page = self.retour;
                    self.dire("Impossible de lire les configurations enregistrées.");
                }
            }
        }
    }
    /// Demande une action au cœur.
    pub(super) fn faire(&self, c: Commande) {
        self.coeur.executer(c);
    }
    pub(super) fn dire(&self, texte: impl Into<String>) {
        self.faire(Commande::Dire(texte.into()));
    }
    fn garder_parametres(&mut self) {
        if self.p.ecrire().is_err() {
            self.dire("Les paramètres n’ont pas pu être enregistrés.");
        }
    }
    fn config_actuelle(e: &Etat) -> Option<Config> {
        let r: Reglages = e.reglages.clone()?;
        let z = e.wco?;
        e.libre().then_some(Config { reglages: r, zero: Some([z[0], z[1]]) })
    }

    /// Une scène 3D à la taille voulue. `None` si la 3D n'est pas disponible.
    fn scene(
        &mut self,
        f: &mut eframe::Frame,
        ctx: &egui::Context,
        clip: Clip,
        q: Rect,
        e: &Etat,
    ) -> Option<TextureId> {
        let ppp = ctx.pixels_per_point();
        let taille = [(q.width() * ppp).round() as i32, (q.height() * ppp).round() as i32];
        let t = ctx.input(|i| i.time) as f32;
        let (k, machine) = if clip == Clip::Machine {
            (0.0, position(e))
        } else if self.p.anime {
            ctx.request_repaint_after(Duration::from_millis(33));
            // calé sur 30 images par seconde
            ((t * 30.0).floor() / 30.0 % clip.duree() / clip.duree(), [0.0; 3])
        } else {
            (clip.pose(), [0.0; 3])
        };
        Some(self.atelier.as_mut()?.scene(f, clip, k, machine, 0.0, taille))
    }

    fn gerer_veille(&mut self, ctx: &egui::Context, e: &Etat) {
        let touche = ctx.input(|i| i.pointer.any_down() || i.pointer.any_released());
        if touche {
            self.touche = Instant::now();
        }
        let occupee = e.usine()
            || !e.mach.au_repos()
            || e.home_en_cours.is_some()
            || e.palpage.is_some()
            || e.calibrage.is_some();
        if occupee {
            self.touche = Instant::now();
            self.veille = None;
        }
        let delai = Duration::from_secs(self.p.veille as u64 * 60);
        #[cfg(feature = "essai")]
        let delai = std::env::var("VEILLE_S").ok().and_then(|s| s.parse().ok()).map_or(delai, Duration::from_secs);
        if self.p.veille > 0 && self.veille.is_none() {
            let reste = delai.saturating_sub(self.touche.elapsed());
            if reste.is_zero() {
                self.veille = Some(Instant::now());
            } else {
                ctx.request_repaint_after(reste);
            }
        }
    }

    /// Jamais pendant un usinage, une préparation ou un mouvement.
    fn gerer_maj(&mut self, ctx: &egui::Context, e: &Etat) {
        // le jumeau est un outil d'essai : il ne se remplace pas tout seul
        if self.jumeau.is_some() {
            return;
        }
        if !self.confirme {
            if self.debut.elapsed() > Duration::from_secs(15) {
                ecran_cnc_coeur::maj::confirmer();
                self.confirme = true;
            } else {
                ctx.request_repaint_after(Duration::from_secs(5));
            }
        }
        if !self.p.maj_auto || e.usine() {
            return;
        }
        if self.confirme && self.recherche.is_none_or(|t| t.elapsed() > CHERCHER_MAJ) {
            self.recherche = Some(Instant::now());
            self.maj.chercher();
        }
        let tranquille = self.veille.is_some() && (e.port.is_none() || e.libre()) && (e.fait <= 1 || !e.home);
        if tranquille {
            match self.maj.suivi() {
                Suivi::Disponible { .. } => self.maj.installer(),
                Suivi::Prete(_) => std::process::exit(REDEMARRER),
                _ => {}
            }
        }
    }
}

/// Position de chaque axe, de 0 à 1. Le Home est à gauche, au fond, en haut.
fn position(e: &Etat) -> [f32; 3] {
    let course = |k: u32, d: f64| {
        e.reglages.as_ref().and_then(|r| r.get(&k)?.parse::<f64>().ok()).filter(|v| *v > 1.0).unwrap_or(d)
    };
    let f = |i: usize, k: u32, d: f64| (e.mpos[i].abs() / course(k, d)).clamp(0.0, 1.0) as f32;
    [f(0, 130, 295.0), 1.0 - f(1, 131, 166.0), 1.0 - f(2, 132, 72.0)]
}

impl eframe::App for App {
    fn raw_input_hook(&mut self, _: &egui::Context, i: &mut egui::RawInput) {
        essai::entrees(i);
    }
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.086, 0.125, 0.169, 1.0]
    }
    fn ui(&mut self, ui: &mut egui::Ui, f: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let fenetre = ctx.content_rect();
        let k = (fenetre.width() / 800.0).min(fenetre.height() / 480.0);
        if (k - 1.0).abs() > 0.005 && k > 0.1 {
            ctx.set_zoom_factor(ctx.zoom_factor() * k);
            ctx.request_repaint();
        }
        let e = self.coeur.etat();
        if e.usine() && !self.avant_usinage {
            self.page = Page::Accueil;
            self.configs.fige = None;
        }
        self.avant_usinage = e.usine();
        self.gerer_veille(&ctx, &e);
        self.gerer_maj(&ctx, &e);
        if self.kiosque {
            ctx.set_cursor_icon(egui::CursorIcon::None);
        }
        let o = (fenetre.size() - egui::vec2(800.0, 480.0)) / 2.0;
        let mut t = Toile { ui, o };
        if self.vue_enseigne(&mut t, &e) {
        } else if self.veille.is_some() {
            self.vue_veille(&mut t, f, &e);
        } else {
            self.vue(&mut t, f, &e);
            self.avis(&t, &e);
            // l'heure change même quand rien ne bouge
            ctx.request_repaint_after(Duration::from_secs(5));
        }
        if let Some(j) = &mut self.jumeau {
            j.montrer(&ctx, f);
        }
    }
}

impl App {
    fn avis(&self, t: &Toile, e: &Etat) {
        let Some((texte, quand)) = &e.avis else { return };
        let reste = Duration::from_secs(5).saturating_sub(quand.elapsed());
        if reste.is_zero() {
            return;
        }
        t.ui.ctx().request_repaint_after(reste);
        // laisse visibles les boutons en haut à droite
        let l = if matches!(self.page, Page::Deplacer(_)) { 460.0 } else { 600.0 };
        let h = t.hauteur(l - 40.0, texte, P::Demi, 22.0, 28.0) + 26.0;
        let q = r(16.0, 12.0, l, h);
        t.aplat(q.expand(3.0), BLANC, 13);
        t.aplat(q, ENCRE, 10);
        t.texte(36.0, 25.0, l - 40.0, texte, P::Demi, 22.0, 28.0, BLANC);
    }
}
pub(crate) const CENTRE: Align2 = Align2::CENTER_CENTER;
