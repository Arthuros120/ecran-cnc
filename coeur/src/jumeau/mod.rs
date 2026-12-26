//! Jumeau numérique de la CNC : une fausse machine complète, pour essayer l'écran sans la vraie.
//!
//! ```text
//!   écran (commandes) ──trames──▶ passerelle.rs ──octets──▶ grbl.rs ──moteurs──▶ monde.rs
//!                     ◀─événements─   (faux gSender)  ◀─lignes──  (carte)  ◀─capteurs──  (machine, pièce)
//! ```
//!
//! Rien ici n'ouvre de port série, de fichier de périphérique ni de connexion réseau : le jumeau ne peut pas
//! atteindre une vraie CNC, même lancé sur le Raspberry Pi. Il se branche du côté des commandes, par une `Ecran`,
//! et ne dépend pas de l'interface : la fenêtre du jumeau ne fait que lire et modifier le `Monde`.

pub mod grbl;
pub mod monde;
pub mod passerelle;

use grbl::{Grbl, Memoire};
use monde::Monde;
use passerelle::Passerelle;
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Le pas de temps de la simulation, en secondes.
pub const PAS: f64 = 0.001;

/// L'écran, vu du faux gSender. Dans l'application, c'est la [`Prise`](crate::Prise) du cœur ;
/// dans les essais, un état nu, sans fil ni horloge.
pub trait Ecran {
    /// La trame suivante envoyée par l'écran, comme gSender la reçoit : `["command", port, "homing"]`,
    /// `["open", port, {…}]`, `["list"]`, ou `["ecran:fichier", nom, texte]` pour un fichier à charger.
    fn recevoir(&mut self) -> Option<Value>;
    /// Un événement de gSender, pour l'écran.
    fn emettre(&mut self, nom: &str, args: &[Value]);
    /// La réponse de gSender à une demande d'ouverture du port : `[null]` si elle a réussi.
    fn connexion_finie(&mut self, reponse: &str);
    /// Ce que l'écran apprend en demandant à gSender quelle CNC est connectée.
    fn brancher(&mut self, port: Option<&str>);
}
impl Ecran for crate::Prise {
    fn recevoir(&mut self) -> Option<Value> {
        crate::Prise::recevoir(self)
    }
    fn emettre(&mut self, nom: &str, args: &[Value]) {
        crate::Prise::emettre(self, nom, args);
    }
    fn connexion_finie(&mut self, reponse: &str) {
        crate::Prise::connexion_finie(self, reponse);
    }
    fn brancher(&mut self, port: Option<&str>) {
        let mut e = self.etat();
        e.lien = true;
        if e.port.as_deref() != port {
            e.oublier_machine();
            e.port = port.map(Into::into);
            if port.is_some() {
                e.connexion = None;
            }
        }
    }
}

pub struct Jumeau {
    pub monde: Monde,
    /// Rien quand la CNC n'a pas de courant.
    pub carte: Option<Grbl>,
    memoire: Memoire,
    pub passerelle: Passerelle,
    /// Ce qui est passé sur le câble : heure, vrai = vers la carte, texte.
    pub console: VecDeque<(f64, bool, String)>,
    /// Vitesse du temps : 1 = temps réel.
    pub allure: f64,
    pub fige: bool,
    /// Sens et vitesse du dernier mouvement, pour les pas perdus lors d'un arrêt net.
    elan: ([f64; 3], f64),
    dossier: Option<PathBuf>,
    garde: Memoire,
}

pub type Partage = Arc<Mutex<Jumeau>>;

fn lire_memoire(d: &Path) -> Option<Memoire> {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(d.join("carte.json")).ok()?).ok()?;
    let trois = |v: &Value| Some([v[0].as_f64()?, v[1].as_f64()?, v[2].as_f64()?]);
    let mut m = Memoire::default();
    for (k, x) in v["reglages"].as_object()? {
        // seuls les réglages que la carte connaît
        if let (Ok(k), Some(x)) = (k.parse::<u32>(), x.as_f64()) {
            if m.reglages.contains_key(&k) {
                m.reglages.insert(k, x);
            }
        }
    }
    for (i, o) in v["origines"].as_array()?.iter().take(6).enumerate() {
        m.origines[i] = trois(o)?;
    }
    (m.g28, m.g30) = (trois(&v["g28"])?, trois(&v["g30"])?);
    Some(m)
}
fn ecrire_memoire(d: &Path, m: &Memoire) {
    let reglages: serde_json::Map<String, Value> = m.reglages.iter().map(|(k, v)| (k.to_string(), json!(v))).collect();
    let v = json!({"reglages": reglages, "origines": m.origines, "g28": m.g28, "g30": m.g30});
    let _ = std::fs::create_dir_all(d);
    let tmp = d.join("carte.tmp");
    if std::fs::write(&tmp, format!("{v:#}\n")).is_ok() {
        let _ = std::fs::rename(tmp, d.join("carte.json"));
    }
}

/// La mémoire d'une carte qui a déjà servi : les réglages relevés sur la vraie machine, et un zéro de pièce
/// (G54) laissé sur le coin de la pièce d'exemple, comme après un usinage précédent.
fn memoire_neuve() -> Memoire {
    let mut m = Memoire::default();
    m.origines[0] = [70.0, -140.0, -60.0];
    m
}

impl Jumeau {
    /// `dossier` : où la carte garde sa mémoire (réglages, origines) d'un lancement à l'autre. Rien : nulle part.
    pub fn neuf(dossier: Option<PathBuf>) -> Self {
        let memoire = dossier.as_deref().and_then(lire_memoire).unwrap_or_else(memoire_neuve);
        Jumeau {
            monde: Monde::default(),
            carte: None,
            garde: memoire.clone(),
            memoire,
            passerelle: Passerelle::default(),
            console: VecDeque::new(),
            allure: 1.0,
            fige: false,
            elan: ([0.0; 3], 0.0),
            dossier,
        }
    }
    /// Comme sur le Pi au démarrage : gSender a déjà ouvert le port de la CNC.
    pub fn connecter(&mut self, p: &mut dyn Ecran) {
        if self.monde.usb && !self.passerelle.ouvert() {
            self.passerelle.ouvrir(p);
            self.redemarrer_carte();
        }
    }
    /// Ouvrir le port redémarre la carte (signal DTR), comme une mise sous tension.
    fn redemarrer_carte(&mut self) {
        if let Some(c) = self.carte.take() {
            self.memoire = c.memoire;
        }
    }
    /// La mémoire permanente de la carte, allumée ou non.
    pub fn memoire(&self) -> &Memoire {
        self.carte.as_ref().map_or(&self.memoire, |c| &c.memoire)
    }
    /// Remet la carte comme le 25/12/2026 : réglages relevés sur la machine, zéro de pièce sur le coin du bois.
    pub fn reglages_usine(&mut self) {
        self.memoire = memoire_neuve();
        if let Some(c) = &mut self.carte {
            c.memoire = memoire_neuve();
            c.remise_a_zero();
        }
    }

    pub fn trame(&mut self, v: &Value, p: &mut dyn Ecran) {
        if self.passerelle.trame(v, p, self.monde.usb) {
            self.redemarrer_carte();
        }
    }

    /// Un pas de temps pour tout le monde.
    pub fn avancer(&mut self, p: &mut dyn Ecran) {
        while let Some(v) = p.recevoir() {
            self.trame(&v, p);
        }
        match (self.monde.sous_tension(), self.carte.is_some()) {
            (true, false) => {
                let mut c = Grbl::allumer(self.memoire.clone());
                c.entrees = self.monde.entrees();
                self.carte = Some(c);
            }
            (false, true) => self.memoire = self.carte.take().unwrap().memoire,
            _ => {}
        }
        if !self.monde.usb {
            self.passerelle.fermer(p);
        }
        let octets = std::mem::take(&mut self.passerelle.vers_carte);
        let mut lignes = vec![];
        if let Some(c) = &mut self.carte {
            if self.monde.usb {
                c.recevoir(&octets);
            }
            c.entrees = self.monde.entrees();
            let avant = c.vitesse;
            c.avancer(PAS);
            let d = std::mem::take(&mut c.parcours);
            let l = d.iter().map(|v| v * v).sum::<f64>().sqrt();
            if l > 0.0 {
                self.elan = (d.map(|v| v / l), avant.max(c.vitesse));
            }
            self.monde.suivre(d, PAS, c.broche);
            if std::mem::take(&mut c.arret_brutal) {
                self.monde.glisser(self.elan.1, self.elan.0);
            }
            lignes = c.lire();
        } else {
            self.monde.suivre([0.0; 3], PAS, 0.0);
        }
        if self.monde.usb {
            for l in lignes {
                self.passerelle.ligne(&l, p);
            }
        }
        self.passerelle.avancer(PAS, p);
        for (vers, l) in self.passerelle.console.drain(..) {
            self.console.push_back((self.monde.t, vers, l));
        }
        while self.console.len() > 400 {
            self.console.pop_front();
        }
    }

    fn garder_memoire(&mut self) {
        let m = self.memoire().clone();
        if m != self.garde {
            if let Some(d) = &self.dossier {
                ecrire_memoire(d, &m);
            }
            self.garde = m;
        }
    }
}

/// Fait vivre le jumeau, sans fin, face à l'écran : la machine à donner à [`Coeur::simule`](crate::Coeur::simule).
pub fn tourner(j: Partage, mut p: crate::Prise) {
    // gSender tourne, sans CNC connectée pour l'instant
    p.brancher(None);
    j.lock().unwrap().connecter(&mut p);
    let (mut dernier, mut retard, mut sauve) = (Instant::now(), 0.0, Instant::now());
    loop {
        std::thread::sleep(Duration::from_millis(8));
        let dt = dernier.elapsed().as_secs_f64();
        dernier = Instant::now();
        let mut j = j.lock().unwrap_or_else(|e| e.into_inner());
        if j.fige {
            // les demandes de l'écran restent en attente
            continue;
        }
        // le retard ne s'accumule pas : un ordinateur trop lent ralentit le jumeau, il ne le fait pas sauter
        retard = (retard + dt * j.allure).min(0.25 * j.allure.max(1.0));
        let avant = (j.monde.q, j.monde.journal.len(), j.console.len());
        while retard >= PAS {
            j.avancer(&mut p);
            retard -= PAS;
        }
        if sauve.elapsed() > Duration::from_secs(1) {
            sauve = Instant::now();
            j.garder_memoire();
        }
        if avant != (j.monde.q, j.monde.journal.len(), j.console.len()) {
            // la fenêtre du jumeau suit, même quand l'état de l'écran n'a pas changé
            p.reveil().dans(Duration::from_millis(30));
        }
    }
}

/// Des fichiers pour essayer : un bon, et un pour chaque refus que l'écran doit savoir montrer.
pub const EXEMPLES: [(&str, &str); 5] = [
    ("plaque-exemple.nc", include_str!("exemples/plaque-exemple.nc")),
    ("pause-en-route.nc", include_str!("exemples/pause-en-route.nc")),
    ("trop-profond.nc", include_str!("exemples/trop-profond.nc")),
    ("trop-large.nc", include_str!("exemples/trop-large.nc")),
    ("ligne-fausse.nc", include_str!("exemples/ligne-fausse.nc")),
];

/// Le dossier du jumeau : tout ce qu'il écrit y reste, à l'écart des données de la vraie CNC.
/// `JUMEAU_CNC` le remplace ; sinon `~/jumeau-cnc`.
pub fn dossier() -> PathBuf {
    std::env::var_os("JUMEAU_CNC").map(PathBuf::from).unwrap_or_else(|| crate::reglages::maison().join("jumeau-cnc"))
}
/// Les paramètres de l'écran, quand il regarde le jumeau.
pub fn parametres(d: &Path) -> PathBuf {
    d.join("parametres.json")
}
/// Les configurations enregistrées par l'écran, quand il regarde le jumeau.
pub fn configurations(d: &Path) -> PathBuf {
    d.join("configurations-cnc")
}
/// Prépare le dossier au premier lancement : les fichiers d'exemple, et des paramètres qui montrent ce dossier
/// à l'écran, sans mise en veille ni mise à jour automatique. Rien de ce qui existe déjà n'est remplacé.
pub fn preparer(d: &Path) -> std::io::Result<()> {
    let gcode = d.join("gcode");
    std::fs::create_dir_all(&gcode)?;
    for (nom, texte) in EXEMPLES {
        let f = gcode.join(nom);
        if !f.exists() {
            std::fs::write(f, texte)?;
        }
    }
    let p = parametres(d);
    if !p.exists() {
        let v = json!({"veille": 0, "maj_auto": false, "dossiers": [gcode]});
        std::fs::write(p, format!("{v:#}\n"))?;
    }
    Ok(())
}

#[cfg(test)]
mod essais;
