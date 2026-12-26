//! Le cœur de l'écran de la CNC : tout ce qui sait et commande, sans rien dessiner.
//!
//! L'interface (le paquet `ecran-cnc`) et le cœur sont séparés comme dans une application Tauri :
//!
//! - l'interface **lit** une copie de l'état avec [`Coeur::etat`] et la dessine ;
//! - elle **demande** une action avec [`Coeur::executer`] et une [`Commande`] ;
//! - le cœur la **réveille** par [`Reveil`] quand l'état a changé.
//!
//! L'interface n'a jamais la main sur l'état lui-même, et ce paquet ne dépend d'aucune bibliothèque graphique :
//! il se compile et s'essaie sans écran.
//!
//! gSender garde toujours la main sur la machine. Le cœur s'y branche comme un client de plus (module `gsender`).

pub mod calibrage;
mod commande;
pub mod configs;
mod demo;
pub mod etat;
pub mod fichiers;
pub mod gcode;
mod gsender;
pub mod journal;
pub mod jumeau;
pub mod maj;
pub mod reglages;
mod reveil;

pub use commande::Commande;
pub use etat::Etat;
pub use gsender::{ip_locale, Prise, PORT_GSENDER};
pub use reveil::Reveil;

use gsender::Liaison;

/// La poignée que l'interface garde sur le cœur. Se copie à volonté : toutes les copies parlent au même cœur.
#[derive(Clone)]
pub struct Coeur {
    l: Liaison,
}

impl Coeur {
    /// Se branche sur gSender. `adresse` : « hôte:port » ; sans elle, gSender est cherché sur ce Pi.
    pub fn ouvrir(adresse: Option<String>, reveil: Reveil) -> Self {
        Coeur { l: Liaison::ouvrir(adresse, reveil) }
    }
    /// Une CNC de démonstration : aucune machine, aucun réseau.
    pub fn demo(reveil: Reveil) -> Self {
        Coeur::simule(reveil, demo::tourner)
    }
    /// Remplace gSender et la machine par `machine`, qui tourne dans son propre fil et parle au cœur
    /// par la [`Prise`] : elle reçoit ce que l'écran envoie, et répond par des événements.
    pub fn simule(reveil: Reveil, machine: impl FnOnce(Prise) + Send + 'static) -> Self {
        Coeur { l: Liaison::simuler(reveil, machine) }
    }

    /// Donne au cœur ce qui dépend de la machine : cale, vitesses, marge. À faire une fois, au lancement.
    pub fn regler(&self, m: reglages::Mesures) {
        self.l.etat().mesures = m;
    }
    /// Une copie de l'état, à dessiner. La changer ne change rien dans le cœur.
    pub fn etat(&self) -> Etat {
        self.l.etat().clone()
    }
    /// Le journal de bord, la ligne la plus récente d'abord.
    pub fn journal(&self) -> Vec<journal::Ligne> {
        self.l.journal().lignes()
    }
    /// Ouvre la page du journal pour un téléphone, sur le port [`journal::PORT`] ; elle se ferme quand la valeur disparaît.
    pub fn servir_journal(&self) -> Option<journal::Service> {
        journal::Service::ouvrir(self.l.journal.clone())
    }
    /// « hôte:port » de gSender, s'il a répondu au moins une fois.
    pub fn adresse(&self) -> Option<String> {
        self.l.adresse()
    }

    /// Le seul chemin de l'interface vers la machine. Ne bloque jamais : les actions longues tournent à part,
    /// et leur avancement se lit dans l'état.
    pub fn executer(&self, c: Commande) {
        use Commande::*;
        let l = &self.l;
        match c {
            ListerPeripheriques => l.lister(),
            Connecter(port) => l.connecter_cnc(&port),
            Home => l.home(),
            RevenirEtape(i) => l.etat().revenir_etape(i),
            EtapeSuivante => l.etat().etape_suivante(),
            ZeroXY => l.zero_xy(),
            Palper => l.palper(),
            GarderPalpage => l.etat().garder_palpage(),
            RefairePalpage => l.etat().refaire_palpage(),
            PieceSuivante => l.etat().piece_suivante(),
            Deplacer(d) => l.jog(d),
            ArreterDeplacement => l.jog_stop(),
            FraiseEnHaut => l.fraise_en_haut(),
            AllerAuZero => l.aller_au_zero(),
            Contour => l.faire_contour(),
            Charger(a) => l.charger(a),
            Demarrer => l.demarrer(),
            Pause => l.pause(),
            Reprendre => l.reprendre(),
            Continuer => l.continuer(),
            Arreter => l.stop(),
            Couper => l.couper(),
            Calibrer { axe, a_l_oeil } => l.calibrer(axe, a_l_oeil),
            CocherVerification => {
                if let Some(c) = l.etat().calibrage.as_mut() {
                    c.verifie = !c.verifie;
                }
            }
            Mesurer => l.mesurer(),
            AvancerALOeil(pas) => l.avancer_a_l_oeil(pas),
            AuBout => {
                if let Some(c) = l.etat().calibrage.as_mut() {
                    c.au_bout = true;
                }
            }
            AjusterLimite(d) => {
                if let Some(c) = l.etat().calibrage.as_mut() {
                    c.ajuster(d);
                }
            }
            EnregistrerLimite => l.enregistrer_limite(),
            AbandonnerCalibrage => l.abandonner_calibrage(),
            Dire(texte) => l.etat().dire(texte),
            EffacerAvis => l.etat().avis = None,
        }
        l.reveiller();
    }
}
