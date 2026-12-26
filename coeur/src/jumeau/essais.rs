//! Le jumeau entier face à l'état de l'écran, sans fenêtre et sans attendre : le temps est celui de la simulation.

use super::monde::Gravite;
use super::*;
use crate::etat::{Etat, Flux, Machine};

/// L'écran, réduit à son état : il reçoit les événements et renvoie les commandes que l'état demande.
#[derive(Default)]
struct FauxEcran {
    e: Etat,
    file: VecDeque<Value>,
    reponses: Vec<String>,
}
impl FauxEcran {
    fn cmd(&mut self, v: Value) {
        let mut t = vec![json!("command"), json!(self.e.port.clone().unwrap_or_default())];
        t.extend(v.as_array().cloned().unwrap());
        self.file.push_back(Value::Array(t));
    }
}
impl FauxEcran {
    /// L'écran mesure ses attentes en temps réel : ici, le temps est celui de la simulation.
    fn vieillir(&mut self) {
        let pas = Duration::from_secs_f64(PAS);
        let vieillir = |t: &mut Option<std::time::Instant>| *t = t.and_then(|t| t.checked_sub(pas));
        vieillir(&mut self.e.home_en_cours);
        if let Some(p) = &mut self.e.palpage {
            vieillir(&mut p.vu);
        }
    }
}
impl Ecran for FauxEcran {
    fn recevoir(&mut self) -> Option<Value> {
        self.file.pop_front()
    }
    fn emettre(&mut self, nom: &str, args: &[Value]) {
        for c in self.e.evenement(nom, args) {
            self.cmd(c);
        }
    }
    fn connexion_finie(&mut self, reponse: &str) {
        self.reponses.push(reponse.into());
    }
    fn brancher(&mut self, port: Option<&str>) {
        self.e.oublier_machine();
        (self.e.lien, self.e.port) = (true, port.map(Into::into));
    }
}

struct Banc {
    j: Jumeau,
    p: FauxEcran,
}
impl Banc {
    fn neuf() -> Self {
        let mut b = Banc { j: Jumeau::neuf(None), p: FauxEcran { e: Etat::nouveau(), ..Default::default() } };
        b.j.connecter(&mut b.p);
        b.passer(1.5);
        b
    }
    /// Une machine dont le Home est fait.
    fn prete() -> Self {
        let mut b = Banc::neuf();
        b.p.cmd(json!(["homing"]));
        assert!(b.attendre(90.0, |b| b.p.e.home), "{:?}", b.p.e.mach);
        b.passer(0.6);
        b
    }
    fn pas(&mut self) {
        self.j.avancer(&mut self.p);
        self.p.vieillir();
    }
    fn passer(&mut self, s: f64) {
        for _ in 0..(s / PAS) as usize {
            self.pas();
        }
    }
    fn attendre(&mut self, max: f64, mut f: impl FnMut(&Banc) -> bool) -> bool {
        for _ in 0..(max / PAS) as usize {
            self.pas();
            if f(self) {
                return true;
            }
        }
        false
    }
    fn gcode(&mut self, l: &[&str]) {
        self.p.cmd(json!(["gcode", l]));
    }
    /// Attend la fin de tout ce qui a été demandé : au repos sans interruption pendant 0,7 s.
    /// (Entre deux lignes, pendant un `G4` par exemple, la carte se dit aussi au repos.)
    fn repos(&mut self) {
        let mut calme = 0;
        let ok = self.attendre(300.0, |b| {
            calme = if b.p.e.mach == Machine::Idle { calme + 1 } else { 0 };
            calme > 700
        });
        assert!(ok, "{:?}", self.p.e.mach);
    }
    /// La préparation complète, comme l'écran la fait : zéro sur le coin de la pièce, palpage, cale retirée.
    fn preparer(&mut self) {
        self.gcode(&["G53 G0 X80 Y-130", "G10 L20 P0 X0 Y0"]);
        self.repos();
        (self.j.monde.cale, self.j.monde.pince) = (true, true);
        self.p.e.palpage = Some(Default::default());
        self.gcode(&[
            "G53 G0 Z-50",
            "G21 G91",
            "G38.2 Z-15 F100",
            "G0 Z2",
            "G38.2 Z-3 F40",
            "G4 P0.15",
            "G10 L20 P0 Z1.6",
            "G0 Z10",
            "G90",
        ]);
        self.repos();
        (self.j.monde.cale, self.j.monde.pince) = (false, false);
        self.p.e.fait = 6;
    }
    fn charger(&mut self, nom: &str) {
        let texte = EXEMPLES.iter().find(|e| e.0 == nom).unwrap().1;
        self.p.file.push_back(json!(["ecran:fichier", nom, texte]));
        self.passer(0.1);
        assert_eq!(self.p.e.fichier.as_deref(), Some(nom));
        // un nouveau fichier fait repalper : ici, la fraise n'a pas changé
        self.p.e.fait = 6;
    }
    fn casse(&self) -> Vec<&String> {
        self.j.monde.journal.iter().filter(|l| l.1 == Gravite::Casse).map(|l| &l.2).collect()
    }
}

#[test]
fn allumage_puis_home() {
    let mut b = Banc::neuf();
    // la carte démarre verrouillée, et gSender a lu ses réglages
    let e = &b.p.e;
    assert_eq!(
        (e.mach, e.alarme.as_deref(), e.course, e.port.as_deref()),
        (Machine::Alarm, Some("Homing"), Some(73.0), Some(passerelle::PORT))
    );
    assert_eq!(e.reglages.as_ref().unwrap().len(), 34);
    // gSender avait déjà ouvert le port : l'écran n'a rien demandé, il ne reçoit pas de réponse
    assert!(b.p.reponses.is_empty());
    let depart = b.j.monde.q;
    b.p.cmd(json!(["homing"]));
    b.passer(0.3);
    assert!(b.p.e.home_en_cours.is_some());
    assert!(b.attendre(90.0, |b| b.p.e.home));
    b.passer(0.6);
    // l'écran lit 0 partout, et la machine y est vraiment, quel que soit l'endroit d'où elle est partie
    let e = &b.p.e;
    assert_eq!((e.mach, e.mpos, e.fait, e.capteurs), (Machine::Idle, [0.0; 3], 1, [false; 3]));
    assert!(depart[0] > 50.0 && b.j.monde.q.iter().all(|v| v.abs() < 0.05), "{:?}", b.j.monde.q);
    assert!(b.j.monde.journal.is_empty(), "{:?}", b.j.monde.journal);
}

#[test]
fn palpage_avec_la_cale() {
    let mut b = Banc::prete();
    b.preparer();
    // le zéro Z est le dessus de la pièce de 12 mm : la fraise est à 72 mm du plateau quand Z est en haut
    let wco = b.p.e.wco.unwrap();
    assert!((wco[2] - (12.0 - 72.0)).abs() < 0.05, "{wco:?}");
    assert!(
        b.p.e.palpage.is_none() && b.p.e.avis.is_none(),
        "{:?} {:?} {:?} {:?} {:?} {:?}",
        b.p.e.avis,
        b.p.e.mach,
        b.p.e.wco,
        b.j.monde.q,
        b.p.e.palpage.as_ref().map(|p| (p.prb, p.vu.map(|v| v.elapsed()))),
        b.j.console.iter().rev().take(12).collect::<Vec<_>>()
    );
    assert!(b.casse().is_empty());
    // pince oubliée : pas de contact, la fraise force sur la cale et la carte passe en alarme 5
    let mut b = Banc::prete();
    b.j.monde.cale = true;
    b.gcode(&["G53 G0 X80 Y-130 Z-50", "G21 G91", "G38.2 Z-15 F100"]);
    assert!(b.attendre(120.0, |b| b.p.e.alarme.as_deref() == Some("5")));
    assert!(b.casse()[0].contains("écrase la cale"));
}

#[test]
fn usinage_complet() {
    let mut b = Banc::prete();
    b.preparer();
    b.charger("plaque-exemple.nc");
    assert_eq!(b.p.e.empechement(), None);
    b.p.cmd(json!(["gcode:start"]));
    b.passer(0.5);
    assert_eq!(b.p.e.flux, Flux::Running);
    assert!(b.attendre(900.0, |b| b.p.e.flux == Flux::Idle), "{} %", b.p.e.pourcent());
    let e = &b.p.e;
    assert!(e.fini.is_some() && e.home && !e.arret && e.pourcent() == 100, "{:?}", e.fini);
    // la matière est partie là où le fichier le dit, à 2,4 mm de profondeur, et rien n'a été heurté
    let p = b.j.monde.piece.as_ref().unwrap();
    assert!((p.dessus(80.0 + 30.0, -130.0 + 5.0, 0.6).unwrap() - 9.6).abs() < 0.02);
    assert_eq!(p.dessus(80.0 + 30.0, -130.0 + 30.0, 0.6), Some(12.0));
    assert!(p.copeaux() > 1000.0);
    assert!(b.j.monde.journal.is_empty(), "{:?}", b.j.monde.journal);
    b.passer(2.0);
    assert!(b.j.monde.broche < 1.0 && b.j.monde.q[2] > -1.5);
}

#[test]
fn pause_arret_et_reprise() {
    let mut b = Banc::prete();
    b.preparer();
    b.charger("pause-en-route.nc");
    b.p.cmd(json!(["gcode:start"]));
    // l'arrêt M0 du fichier : gSender se met en pause et dit pourquoi
    assert!(b.attendre(300.0, |b| b.p.e.flux == Flux::Paused && b.p.e.job.pause_fichier));
    b.repos();
    b.p.cmd(json!(["gcode:resume"]));
    b.passer(1.5);
    assert_eq!(b.p.e.flux, Flux::Running);
    // Stop, comme l'écran le fait : pause, attendre l'arrêt complet, puis arrêt
    assert!(b.attendre(60.0, |b| b.p.e.mach == Machine::Run && b.j.monde.broche > 11000.0 && b.j.monde.bout() < 12.0));
    b.p.cmd(json!(["gcode:pause"]));
    assert!(b.attendre(10.0, |b| b.p.e.mach == Machine::Hold && b.p.e.sous == 0));
    b.p.cmd(json!(["gcode:stop", {"force": true}]));
    assert!(b.attendre(5.0, |b| b.p.e.flux == Flux::Idle));
    b.passer(1.5);
    let e = &b.p.e;
    assert!(e.mach == Machine::Idle && e.alarme.is_none() && e.arret, "{:?} {:?}", e.mach, e.alarme);
    assert_eq!(b.j.monde.perdus.map(|v| (v * 1000.0).round()), [0.0; 3]);
}

#[test]
fn arret_brutal_et_pas_perdus() {
    let mut b = Banc::prete();
    b.gcode(&["G53 G0 X200"]);
    assert!(b.attendre(20.0, |b| b.j.monde.q[0] > 100.0));
    b.p.cmd(json!(["reset"]));
    assert!(b.attendre(2.0, |b| b.p.e.mach == Machine::Alarm));
    assert!(b.j.console.iter().any(|l| l.2 == "ALARM:3"));
    assert!(b.j.monde.perdus[0].abs() > 0.05, "{:?}", b.j.monde.perdus);
    // un Home rattrape tout
    b.p.cmd(json!(["homing"]));
    assert!(b.attendre(90.0, |b| b.p.e.home));
    assert!(b.j.monde.q.iter().all(|v| v.abs() < 0.05));
}

#[test]
fn refus_de_la_carte() {
    let mut b = Banc::prete();
    b.preparer();
    // un fichier avec une ligne fausse : gSender se met en pause sur l'erreur
    b.charger("ligne-fausse.nc");
    b.p.cmd(json!(["gcode:start"]));
    assert!(b.attendre(60.0, |b| b.p.e.job.pause_erreur.is_some()));
    assert_eq!(b.p.e.job.pause_erreur.as_deref(), Some("error:20"));
    // un fichier plus large que la machine : alarme 2 avant de sortir de la course
    let mut b = Banc::prete();
    b.preparer();
    b.charger("trop-large.nc");
    b.p.cmd(json!(["gcode:start"]));
    assert!(b.attendre(120.0, |b| b.p.e.alarme.as_deref() == Some("2")));
    assert!(b.j.monde.q[0] < 296.0 && b.casse().is_empty());
    // et l'écran sait d'avance qu'un fichier descend trop bas
    let mut b = Banc::prete();
    b.preparer();
    b.charger("trop-profond.nc");
    b.p.e.fait = 6;
    assert_eq!(b.p.e.empechement(), Some("Fichier trop profond"));
}

#[test]
fn cable_et_courant() {
    let mut b = Banc::prete();
    // câble USB retiré : gSender ferme le port, l'écran n'a plus de CNC
    b.j.monde.usb = false;
    b.passer(0.1);
    assert!(b.p.e.port.is_none() && b.p.e.mach == Machine::Inconnue);
    b.p.file.push_back(json!(["list"]));
    b.passer(0.1);
    assert_eq!(b.p.e.peripheriques.as_ref().unwrap().iter().filter(|p| p.cnc).count(), 0);
    b.j.monde.usb = true;
    b.p.file.extend([json!(["list"]), json!(["open", passerelle::PORT, {"baudrate": 115200}])]);
    b.passer(1.5);
    assert_eq!((b.p.e.port.as_deref(), b.p.e.mach), (Some(passerelle::PORT), Machine::Alarm));
    // cette fois l'écran a demandé la connexion : gSender lui répond qu'elle est faite
    assert_eq!(b.p.reponses, ["[null]"]);
    // CNC éteinte, câble branché : le port s'ouvre mais la carte se tait
    let mut b = Banc::prete();
    b.gcode(&["G53 G0 X50"]);
    b.repos();
    b.j.monde.interrupteur = false;
    b.passer(6.0);
    b.p.cmd(json!(["homing"]));
    b.passer(3.0);
    assert!(b.j.carte.is_none() && !b.p.e.home);
    // rallumée : la carte a oublié sa position, et repart verrouillée
    b.j.monde.interrupteur = true;
    b.passer(1.0);
    assert_eq!(
        (b.p.e.mach, b.j.carte.as_ref().unwrap().mpos, b.j.monde.q[0].round()),
        (Machine::Alarm, [0.0; 3], 50.0)
    );
}

#[test]
fn memoire_de_la_carte() {
    let d = std::env::temp_dir().join(format!("jumeau-essai-{}", std::process::id()));
    let mut j = Jumeau::neuf(Some(d.clone()));
    let mut p = FauxEcran { e: Etat::nouveau(), ..Default::default() };
    j.connecter(&mut p);
    for _ in 0..1500 {
        j.avancer(&mut p);
    }
    p.cmd(json!(["gcode", ["$132=70.5", "$$"]]));
    for _ in 0..1500 {
        j.avancer(&mut p);
    }
    assert_eq!(p.e.course, Some(70.5));
    j.garder_memoire();
    assert_eq!(Jumeau::neuf(Some(d.clone())).memoire().reglages[&132], 70.5);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn arret_d_urgence_en_plein_usinage() {
    let mut b = Banc::prete();
    b.preparer();
    b.charger("plaque-exemple.nc");
    b.p.cmd(json!(["gcode:start"]));
    assert!(b.attendre(60.0, |b| b.p.e.flux == Flux::Running && b.p.e.mach == Machine::Run));
    b.passer(5.0);
    // le bouton coupe l'alimentation : la carte se tait, puis redémarre quand on le relâche
    b.j.monde.urgence = true;
    b.passer(3.0);
    b.j.monde.urgence = false;
    assert!(b.attendre(10.0, |b| b.p.e.alarme.is_some()), "{:?}", b.p.e.mach);
    // comme le vrai gSender 1.6.6, la passerelle garde le fichier « en cours » : c'est à l'écran de montrer l'alarme
    assert!(b.p.e.usine() && b.p.e.alarme.as_deref() == Some("Homing"));
    // « Refaire le Home » passe par un reset, qui arrête l'envoi ; rien ne repart tout seul ensuite
    b.p.cmd(json!(["reset"]));
    assert!(b.attendre(5.0, |b| !b.p.e.usine()));
    b.p.cmd(json!(["homing"]));
    assert!(b.attendre(90.0, |b| b.p.e.home));
    b.passer(5.0);
    assert!(b.p.e.mach == Machine::Idle && b.p.e.flux == Flux::Idle);
}
