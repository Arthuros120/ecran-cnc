//! Une carte GRBL 1.1f simulée : elle reçoit les mêmes octets qu'une vraie carte et répond les mêmes lignes.
//!
//! Rien ici ne touche au réseau, aux fichiers ni à l'horloge : le temps avance seulement par `avancer`.
//! La carte ne connaît du monde que ses entrées (capteurs de fin de course, palpeur) et ne sait pas où sont
//! vraiment les axes : comme la vraie, elle compte ses pas (`mpos`). C'est `monde.rs` qui tient la vérité.
//!
//! Suit GRBL 1.1f tel qu'il est publié, compilé avec `HOMING_FORCE_SET_ORIGIN` (le Home vaut 0 sur chaque axe),
//! ce que la carte de la LUNYEE 3018 Pro Ultra montre. Non simulés : mode vérification (`$C`), porte de sécurité,
//! lignes de démarrage (`$N`), mode laser, arcs hors du plan XY.

use std::collections::{BTreeMap, VecDeque};

/// Taille du tampon de réception série, en octets.
pub const TAMPON_RX: usize = 128;
/// Mouvements que le planificateur garde d'avance.
pub const BLOCS: usize = 15;
const AXES: [char; 3] = ['X', 'Y', 'Z'];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Idle,
    Run,
    Hold,
    Jog,
    Alarm,
    Home,
    Sleep,
}

/// Ce que la carte lit sur ses broches.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Entrees {
    /// Un capteur de l'axe est enfoncé (les deux bouts d'un axe partagent la même broche).
    pub limites: [bool; 3],
    pub palpeur: bool,
}

/// Réglages relevés sur la machine de Pascal le 25/12/2026 (`$132` corrigé à 73 le même jour).
pub fn reglages_usine() -> BTreeMap<u32, f64> {
    [
        (0, 10.0),
        (1, 25.0),
        (2, 0.0),
        (3, 6.0),
        (4, 0.0),
        (5, 0.0),
        (6, 0.0),
        (10, 115.0),
        (11, 0.010),
        (12, 0.002),
        (13, 0.0),
        (20, 1.0),
        (21, 1.0),
        (22, 1.0),
        (23, 1.0),
        (24, 25.0),
        (25, 500.0),
        (26, 250.0),
        (27, 2.0),
        (30, 12000.0),
        (31, 0.0),
        (32, 0.0),
        (100, 800.0),
        (101, 800.0),
        (102, 800.0),
        (110, 2000.0),
        (111, 2000.0),
        (112, 100.0),
        (120, 20.0),
        (121, 20.0),
        (122, 20.0),
        (130, 295.0),
        (131, 166.0),
        (132, 73.0),
    ]
    .into()
}
const ENTIERS: [u32; 16] = [0, 1, 2, 3, 4, 5, 6, 10, 13, 20, 21, 22, 23, 26, 30, 32];

#[derive(Clone, Debug)]
struct Bloc {
    but: [f64; 3],
    unite: [f64; 3],
    longueur: f64,
    /// Vitesse demandée, en mm/s, avant correction.
    nominale: f64,
    acc: f64,
    /// Vitesse d'entrée retenue, et la plus grande que l'angle avec le bloc précédent permet.
    entree: f64,
    jonction: f64,
    rapide: bool,
    jog: bool,
    sonde: bool,
}

#[derive(Clone, Debug)]
enum Action {
    /// Attendre que tout ce qui est planifié soit fait.
    Sync,
    Bouger(Bloc),
    Pause(f64),
    Broche(f64),
    /// But, vitesse en mm/min, vrai si l'on cherche le contact, vrai si l'absence de contact est une alarme.
    Sonde([f64; 3], f64, bool, bool),
    FinProgramme,
    Attendre,
    Home,
    /// Mouvement refusé par les limites logicielles : freiner, puis alarme 2.
    HorsLimites,
}

#[derive(Clone, Debug)]
struct Modal {
    mouvement: u8,
    absolu: bool,
    pouces: bool,
    wcs: usize,
    avance: f64,
    vitesse_broche: f64,
    broche: u8,
    arrosage: u8,
    outil: u32,
}
impl Default for Modal {
    fn default() -> Self {
        Modal {
            mouvement: 0,
            absolu: true,
            pouces: false,
            wcs: 0,
            avance: 0.0,
            vitesse_broche: 0.0,
            broche: 5,
            arrosage: 9,
            outil: 0,
        }
    }
}

struct Home {
    /// Rang du cycle (0 : Z, 1 : X et Y) et de la phase dans le cycle (0 à 3).
    cycle: usize,
    phase: usize,
    parcouru: f64,
    /// Axes du cycle qui ont encore à bouger dans cette phase.
    actifs: [bool; 3],
    attente: f64,
}
const CYCLES: [[bool; 3]; 2] = [[false, false, true], [true, true, false]];

/// La mémoire permanente de la carte.
#[derive(Clone, Debug, PartialEq)]
pub struct Memoire {
    pub reglages: BTreeMap<u32, f64>,
    /// G54 à G59.
    pub origines: [[f64; 3]; 6],
    pub g28: [f64; 3],
    pub g30: [f64; 3],
}
impl Default for Memoire {
    fn default() -> Self {
        Memoire { reglages: reglages_usine(), origines: [[0.0; 3]; 6], g28: [0.0; 3], g30: [0.0; 3] }
    }
}

pub struct Grbl {
    pub memoire: Memoire,
    pub mode: Mode,
    /// Position comptée par la carte, en mm.
    pub mpos: [f64; 3],
    pub entrees: Entrees,
    /// Vitesse commandée à la broche, en tr/min ; 0 à l'arrêt.
    pub broche: f64,
    /// Vitesse actuelle le long du trajet, en mm/s.
    pub vitesse: f64,
    /// Chemin commandé aux moteurs depuis la dernière lecture, en mm : ce que le monde doit suivre.
    pub parcours: [f64; 3],
    limites_vues: [bool; 3],
    /// Vrai une fois : la carte vient de s'arrêter net en plein mouvement (pas perdus).
    pub arret_brutal: bool,
    hold_fini: bool,
    frein: bool,
    annule_jog: bool,
    alarme: Option<u8>,
    /// Alarme qui bloque tout jusqu'à la remise à zéro.
    verrou: bool,
    plan_pos: [f64; 3],
    plan: VecDeque<Bloc>,
    fait: f64,
    octets: Vec<u8>,
    lignes: VecDeque<String>,
    en_cours: Option<VecDeque<Action>>,
    pause: f64,
    sonde: Option<(bool, bool, bool)>,
    modal: Modal,
    g92: [f64; 3],
    tlo: f64,
    prb: ([f64; 3], bool),
    home: Option<Home>,
    rapport_voulu: bool,
    compte_wco: u32,
    compte_ov: u32,
    correction: [f64; 3],
    sortie: Vec<String>,
}

fn norme(v: [f64; 3]) -> f64 {
    v.iter().map(|x| x * x).sum::<f64>().sqrt()
}

impl Grbl {
    /// Mise sous tension : la carte ne sait pas où sont ses axes, elle compte depuis 0.
    pub fn allumer(memoire: Memoire) -> Self {
        let mut g = Grbl {
            memoire,
            mode: Mode::Idle,
            mpos: [0.0; 3],
            entrees: Entrees::default(),
            broche: 0.0,
            vitesse: 0.0,
            arret_brutal: false,
            parcours: [0.0; 3],
            limites_vues: [false; 3],
            hold_fini: false,
            frein: false,
            annule_jog: false,
            alarme: None,
            verrou: false,
            plan_pos: [0.0; 3],
            plan: VecDeque::new(),
            fait: 0.0,
            octets: vec![],
            lignes: VecDeque::new(),
            en_cours: None,
            pause: 0.0,
            sonde: None,
            modal: Modal::default(),
            g92: [0.0; 3],
            tlo: 0.0,
            prb: ([0.0; 3], false),
            home: None,
            rapport_voulu: false,
            compte_wco: 0,
            compte_ov: 0,
            correction: [100.0; 3],
            sortie: vec![],
        };
        if g.r(22) != 0.0 {
            g.mode = Mode::Alarm;
        }
        g.accueil();
        g
    }

    fn r(&self, k: u32) -> f64 {
        self.memoire.reglages.get(&k).copied().unwrap_or(0.0)
    }
    fn dire(&mut self, t: impl Into<String>) {
        self.sortie.push(t.into());
    }
    /// Les lignes envoyées par la carte depuis le dernier appel.
    pub fn lire(&mut self) -> Vec<String> {
        std::mem::take(&mut self.sortie)
    }
    pub fn alarme(&self) -> Option<u8> {
        self.alarme
    }
    /// Place libre dans le tampon de réception.
    pub fn place_rx(&self) -> usize {
        TAMPON_RX.saturating_sub(self.octets.len() + self.lignes.iter().map(|l| l.len() + 1).sum::<usize>())
    }
    pub fn decalage(&self) -> [f64; 3] {
        let mut w = [0, 1, 2].map(|i| self.memoire.origines[self.modal.wcs][i] + self.g92[i]);
        w[2] += self.tlo;
        w
    }
    pub fn en_mouvement(&self) -> bool {
        self.vitesse > 0.0
            || self.home.is_some()
            || matches!(self.mode, Mode::Run | Mode::Jog)
            || (self.mode == Mode::Hold && !self.hold_fini)
    }

    fn accueil(&mut self) {
        self.dire("");
        self.dire("Grbl 1.1f ['$' for help]");
        if self.mode == Mode::Alarm {
            self.dire("[MSG:'$H'|'$X' to unlock]");
        }
        if self.r(21) != 0.0 && self.entrees.limites.contains(&true) {
            self.mode = Mode::Alarm;
            self.dire("[MSG:Check Limits]");
        }
    }

    // ---------- réception ----------

    /// Les octets arrivent comme sur le câble : les commandes immédiates passent devant tout le reste.
    pub fn recevoir(&mut self, octets: &[u8]) {
        for &o in octets {
            match o {
                b'?' => self.rapport_voulu = true,
                b'!' => self.suspendre(),
                b'~' => self.reprendre(),
                0x18 => self.remise_a_zero(),
                0x85 => self.annuler_jog(),
                0x90 => self.correction[0] = 100.0,
                0x91 => self.correction[0] = (self.correction[0] + 10.0).min(200.0),
                0x92 => self.correction[0] = (self.correction[0] - 10.0).max(10.0),
                0x93 => self.correction[0] = (self.correction[0] + 1.0).min(200.0),
                0x94 => self.correction[0] = (self.correction[0] - 1.0).max(10.0),
                0x95 => self.correction[1] = 100.0,
                0x96 => self.correction[1] = 50.0,
                0x97 => self.correction[1] = 25.0,
                0x99 => self.correction[2] = 100.0,
                0x9A => self.correction[2] = (self.correction[2] + 10.0).min(200.0),
                0x9B => self.correction[2] = (self.correction[2] - 10.0).max(10.0),
                0x9C => self.correction[2] = (self.correction[2] + 1.0).min(200.0),
                0x9D => self.correction[2] = (self.correction[2] - 1.0).max(10.0),
                0x80..=0xFF => {}
                b'\r' => {}
                b'\n' => {
                    if !self.octets.is_empty() || self.place_rx() > 0 {
                        let l = String::from_utf8_lossy(&std::mem::take(&mut self.octets)).into_owned();
                        self.lignes.push_back(l);
                    }
                }
                // tampon plein : l'octet est perdu, comme sur la vraie carte
                _ if self.place_rx() == 0 => {}
                _ => self.octets.push(o),
            }
        }
    }

    fn suspendre(&mut self) {
        match self.mode {
            Mode::Jog => self.annuler_jog(),
            Mode::Run => {
                (self.mode, self.frein, self.hold_fini) = (Mode::Hold, true, false);
            }
            Mode::Idle => {
                (self.mode, self.frein, self.hold_fini) = (Mode::Hold, true, true);
            }
            _ => {}
        }
    }
    fn reprendre(&mut self) {
        if self.mode == Mode::Hold && self.hold_fini && !self.verrou {
            self.frein = false;
            self.mode = if self.plan.is_empty() { Mode::Idle } else { Mode::Run };
        }
    }
    fn annuler_jog(&mut self) {
        if self.mode == Mode::Jog {
            (self.frein, self.annule_jog) = (true, true);
        }
    }
    /// Ctrl-X. En plein mouvement, la carte coupe net : alarme 3 et position à refaire.
    pub fn remise_a_zero(&mut self) {
        let bougeait = self.en_mouvement();
        if bougeait {
            let code = if self.home.is_some() { 6 } else { 3 };
            self.arret_brutal |= self.vitesse > 0.0 || self.home.is_some();
            self.dire(format!("ALARM:{code}"));
            self.alarme = Some(code);
            self.mode = Mode::Alarm;
        } else if self.mode != Mode::Alarm && self.mode != Mode::Sleep {
            self.mode = Mode::Idle;
            self.alarme = None;
        } else {
            self.mode = Mode::Alarm;
        }
        self.plan.clear();
        self.lignes.clear();
        self.octets.clear();
        (self.en_cours, self.home, self.sonde) = (None, None, None);
        (self.vitesse, self.fait, self.pause, self.broche) = (0.0, 0.0, 0.0, 0.0);
        (self.frein, self.annule_jog, self.hold_fini, self.verrou) = (false, false, false, false);
        self.plan_pos = self.mpos;
        self.modal = Modal { wcs: 0, ..Modal::default() };
        (self.g92, self.correction) = ([0.0; 3], [100.0; 3]);
        (self.compte_wco, self.compte_ov) = (0, 0);
        self.accueil();
    }

    fn alarmer(&mut self, code: u8, bloque: bool) {
        self.dire(format!("ALARM:{code}"));
        self.alarme = Some(code);
        self.mode = Mode::Alarm;
        if bloque {
            self.verrou = true;
            self.dire("[MSG:Reset to continue]");
            self.plan.clear();
            self.lignes.clear();
            (self.en_cours, self.home, self.sonde) = (None, None, None);
            (self.vitesse, self.fait, self.broche, self.frein) = (0.0, 0.0, 0.0, false);
            self.plan_pos = self.mpos;
        }
    }

    // ---------- le temps ----------

    /// Fait vivre la carte pendant `dt` secondes. À appeler à petits pas (1 ms) : les entrées sont lues à chaque pas.
    pub fn avancer(&mut self, dt: f64) {
        if self.home.is_some() {
            self.limites_vues = self.entrees.limites;
            self.pas_home(dt);
        } else {
            self.surveiller_limites();
            self.pas_mouvement(dt);
            self.pas_lignes(dt);
        }
        if self.rapport_voulu && self.home.is_none() {
            self.rapport_voulu = false;
            let r = self.rapport();
            self.dire(r);
        }
    }

    fn surveiller_limites(&mut self) {
        // comme la vraie carte : c'est le changement d'une broche qui déclenche, à l'appui comme au relâchement
        let change = std::mem::replace(&mut self.limites_vues, self.entrees.limites) != self.entrees.limites;
        if !change || self.r(21) == 0.0 || self.mode == Mode::Alarm {
            return;
        }
        self.arret_brutal |= self.vitesse > 0.0;
        self.alarmer(1, true);
    }

    fn pas_mouvement(&mut self, dt: f64) {
        if self.verrou {
            return;
        }
        let Some(b) = self.plan.front().cloned() else {
            self.vitesse = 0.0;
            self.fin_de_trajet();
            return;
        };
        if self.mode == Mode::Idle {
            self.mode = if b.jog { Mode::Jog } else { Mode::Run };
        }
        if b.sonde {
            if let Some((vers, _, false)) = self.sonde {
                if self.entrees.palpeur == vers {
                    // la position du contact est notée tout de suite, puis l'axe freine
                    self.prb = (self.mpos, true);
                    self.sonde = self.sonde.map(|s| (s.0, s.1, true));
                    self.frein = true;
                }
            }
        }
        let k = if b.rapide { self.correction[1] } else { self.correction[0] } / 100.0;
        let nominale = b.nominale * if b.jog || b.sonde { 1.0 } else { k };
        let reste = b.longueur - self.fait;
        let sortie = if self.frein { 0.0 } else { self.plan.get(1).map_or(0.0, |s| s.entree).min(nominale) };
        let v = self.vitesse;
        let freinage = (v * v - sortie * sortie) / (2.0 * b.acc);
        let v = if self.frein {
            (v - b.acc * dt).max(0.0)
        } else if freinage >= reste - v * dt {
            (v - b.acc * dt).max(sortie).max(0.02)
        } else if v > nominale {
            (v - b.acc * dt).max(nominale)
        } else {
            (v + b.acc * dt).min(nominale)
        };
        self.vitesse = v;
        let mut d = v * dt;
        if self.frein && v == 0.0 {
            return self.arrete();
        }
        // un pas peut finir un bloc et entamer le suivant
        while d > 0.0 {
            let Some(b) = self.plan.front() else { break };
            let reste = b.longueur - self.fait;
            if d < reste {
                self.fait += d;
                let p = [0, 1, 2].map(|i| b.but[i] - b.unite[i] * (b.longueur - self.fait));
                self.aller(p);
                break;
            }
            d -= reste;
            let p = b.but;
            self.aller(p);
            self.fait = 0.0;
            self.plan.pop_front();
        }
        if self.plan.is_empty() {
            self.vitesse = 0.0;
            self.fin_de_trajet();
        }
    }
    /// Freinage terminé : pause, annulation d'un jog ou contact du palpeur.
    fn arrete(&mut self) {
        if self.annule_jog || matches!(self.sonde, Some((_, _, true))) {
            self.plan.clear();
            self.fait = 0.0;
            self.plan_pos = self.mpos;
            (self.frein, self.annule_jog) = (false, false);
            self.fin_de_trajet();
        } else if self.mode == Mode::Hold {
            self.hold_fini = true;
        }
    }
    fn aller(&mut self, p: [f64; 3]) {
        for i in 0..3 {
            self.parcours[i] += p[i] - self.mpos[i];
        }
        self.mpos = p;
    }
    fn fin_de_trajet(&mut self) {
        if matches!(self.mode, Mode::Run | Mode::Jog) {
            self.mode = Mode::Idle;
        }
    }

    fn replanifier(&mut self) {
        let n = self.plan.len();
        let mut suivant: f64 = 0.0;
        for i in (1..n).rev() {
            let b = &mut self.plan[i];
            b.entree = b.jonction.min((suivant * suivant + 2.0 * b.acc * b.longueur).sqrt());
            suivant = b.entree;
        }
        let mut v = self.vitesse;
        for i in 0..n {
            let b = &mut self.plan[i];
            if i > 0 {
                b.entree = b.entree.min(v);
            }
            let l = if i == 0 { b.longueur - self.fait } else { b.longueur };
            let depart = if i == 0 { v } else { b.entree };
            v = (depart * depart + 2.0 * b.acc * l).sqrt().min(b.nominale);
        }
    }

    /// Prépare un mouvement en ligne droite. `avance` en mm/min ; rien si la distance est nulle.
    fn bloc(&self, de: [f64; 3], but: [f64; 3], avance: f64, rapide: bool, jog: bool) -> Option<Bloc> {
        let d = [0, 1, 2].map(|i| but[i] - de[i]);
        let longueur = norme(d);
        if longueur < 1e-6 {
            return None;
        }
        let unite = d.map(|v| v / longueur);
        let borne = |base: u32| {
            (0..3)
                .filter(|&i| unite[i].abs() > 1e-9)
                .map(|i| self.r(base + i as u32) / unite[i].abs())
                .fold(f64::MAX, f64::min)
        };
        let (vmax, acc) = (borne(110) / 60.0, borne(120));
        let nominale = if rapide { vmax } else { (avance / 60.0).min(vmax) };
        Some(Bloc { but, unite, longueur, nominale, acc, entree: 0.0, jonction: 0.0, rapide, jog, sonde: false })
    }
    fn planifier(&mut self, mut b: Bloc) {
        if let Some(p) = self.plan.back() {
            // vitesse permise par l'angle entre les deux mouvements, selon l'écart toléré ($11)
            let cos = -(0..3).map(|i| p.unite[i] * b.unite[i]).sum::<f64>();
            b.jonction = if cos > 0.999999 {
                0.0
            } else if cos < -0.999999 {
                f64::MAX
            } else {
                let s = (0.5 * (1.0 - cos)).sqrt();
                (p.acc.min(b.acc) * self.r(11) * s / (1.0 - s)).sqrt()
            }
            .min(p.nominale)
            .min(b.nominale);
        }
        self.plan.push_back(b);
        self.replanifier();
    }

    // ---------- les lignes ----------

    fn pas_lignes(&mut self, dt: f64) {
        // pendant une pause ou une alarme bloquante, la carte n'écoute plus que les commandes immédiates
        if self.verrou || self.mode == Mode::Hold || self.mode == Mode::Sleep {
            return;
        }
        loop {
            if self.en_cours.is_none() {
                let Some(l) = self.lignes.pop_front() else { return };
                match self.executer(&l) {
                    Ok(a) => self.en_cours = Some(a),
                    Err(code) => {
                        self.dire(format!("error:{code}"));
                        continue;
                    }
                }
            }
            let libre = self.plan.is_empty() && self.vitesse == 0.0;
            let Some(a) = self.en_cours.as_mut().and_then(|a| a.front().cloned()) else {
                self.en_cours = None;
                self.dire("ok");
                continue;
            };
            let fini = match a {
                Action::Sync => libre,
                Action::Home => self.home.is_none(),
                Action::Bouger(b) => {
                    if self.plan.len() < BLOCS {
                        self.mode = if b.jog { Mode::Jog } else { Mode::Run };
                        self.planifier(b);
                        true
                    } else {
                        false
                    }
                }
                Action::Pause(s) => {
                    if self.pause == 0.0 {
                        self.pause = s.max(1e-9);
                    }
                    self.pause = (self.pause - dt).max(0.0);
                    self.pause == 0.0
                }
                Action::Broche(v) => {
                    self.broche = v;
                    true
                }
                Action::Sonde(but, avance, vers, strict) => self.pas_sonde(but, avance, vers, strict),
                Action::FinProgramme => {
                    self.modal = Modal {
                        avance: self.modal.avance,
                        vitesse_broche: self.modal.vitesse_broche,
                        outil: self.modal.outil,
                        ..Modal::default()
                    };
                    self.broche = 0.0;
                    self.correction = [100.0; 3];
                    self.dire("[MSG:Pgm End]");
                    true
                }
                Action::Attendre => {
                    (self.mode, self.hold_fini, self.frein) = (Mode::Hold, true, true);
                    self.en_cours.as_mut().unwrap().pop_front();
                    return;
                }
                Action::HorsLimites => {
                    self.frein = true;
                    if libre || self.vitesse == 0.0 {
                        return self.alarmer(2, true);
                    }
                    false
                }
            };
            if !fini {
                return;
            }
            if let Some(a) = self.en_cours.as_mut() {
                a.pop_front();
            }
        }
    }

    fn pas_sonde(&mut self, but: [f64; 3], avance: f64, vers: bool, strict: bool) -> bool {
        match self.sonde {
            None => {
                if self.entrees.palpeur == vers {
                    // déjà en contact avant de partir
                    self.alarmer(4, false);
                    return true;
                }
                let Some(mut b) = self.bloc(self.mpos, but, avance, false, false) else { return true };
                b.sonde = true;
                self.sonde = Some((vers, strict, false));
                self.prb.1 = false;
                self.planifier(b);
                false
            }
            Some((_, strict, touche)) => {
                if !self.plan.is_empty() || self.vitesse > 0.0 {
                    return false;
                }
                self.sonde = None;
                self.plan_pos = self.mpos;
                if !touche {
                    self.prb = (self.mpos, false);
                    if strict {
                        self.alarmer(5, false);
                        return true;
                    }
                }
                let p = self.prb.0;
                self.dire(format!("[PRB:{:.3},{:.3},{:.3}:{}]", p[0], p[1], p[2], touche as u8));
                true
            }
        }
    }

    fn executer(&mut self, brut: &str) -> Result<VecDeque<Action>, u8> {
        let l: String =
            sans_commentaire(brut).chars().filter(|c| !c.is_whitespace()).collect::<String>().to_uppercase();
        if l.is_empty() {
            return Ok(VecDeque::new());
        }
        if let Some(s) = l.strip_prefix('$') {
            return self.systeme(s);
        }
        if self.mode == Mode::Alarm {
            return Err(9);
        }
        if self.mode == Mode::Jog {
            return Err(8);
        }
        self.gcode(&l, false)
    }
    fn gcode(&mut self, l: &str, jog: bool) -> Result<VecDeque<Action>, u8> {
        let (modal, position) = (self.modal.clone(), self.plan_pos);
        let r = self.gcode_lu(l, jog);
        if r.is_err() {
            // une ligne refusée ne change rien
            (self.modal, self.plan_pos) = (modal, position);
        }
        r
    }

    fn systeme(&mut self, s: &str) -> Result<VecDeque<Action>, u8> {
        let repos = self.mode == Mode::Idle;
        let repos_ou_alarme = repos || self.mode == Mode::Alarm;
        let mut a = VecDeque::new();
        match s {
            "" => self.dire("[HLP:$$ $# $G $I $N $x=val $Nx=line $J=line $SLP $C $X $H ~ ! ? ctrl-x]"),
            "$" => {
                if !repos_ou_alarme {
                    return Err(8);
                }
                for (k, v) in self.memoire.reglages.clone() {
                    self.dire(if ENTIERS.contains(&k) { format!("${k}={v:.0}") } else { format!("${k}={v:.3}") });
                }
            }
            "#" => {
                if !repos_ou_alarme {
                    return Err(8);
                }
                let p = |n: &str, v: [f64; 3]| format!("[{n}:{:.3},{:.3},{:.3}]", v[0], v[1], v[2]);
                for i in 0..6 {
                    self.dire(p(&format!("G{}", 54 + i), self.memoire.origines[i]));
                }
                self.dire(p("G28", self.memoire.g28));
                self.dire(p("G30", self.memoire.g30));
                self.dire(p("G92", self.g92));
                self.dire(format!("[TLO:{:.3}]", self.tlo));
                let q = self.prb;
                self.dire(format!("[PRB:{:.3},{:.3},{:.3}:{}]", q.0[0], q.0[1], q.0[2], q.1 as u8));
            }
            "G" => {
                let m = &self.modal;
                let mouvement = match m.mouvement {
                    0 => "G0".into(),
                    n => format!("G{n}"),
                };
                self.dire(format!(
                    "[GC:{mouvement} G{} G17 G{} G{} G94 M{} M{} T{} F{:.0} S{:.0}]",
                    54 + m.wcs,
                    if m.pouces { 20 } else { 21 },
                    if m.absolu { 90 } else { 91 },
                    m.broche,
                    m.arrosage,
                    m.outil,
                    m.avance,
                    m.vitesse_broche
                ));
            }
            "I" => {
                self.dire("[VER:1.1f.20170801:]");
                self.dire(format!("[OPT:VZ,{BLOCS},{TAMPON_RX}]"));
            }
            "X" => {
                if self.mode == Mode::Alarm {
                    self.dire("[MSG:Caution: Unlocked]");
                    (self.mode, self.alarme) = (Mode::Idle, None);
                }
            }
            "H" => {
                if self.r(22) == 0.0 {
                    return Err(5);
                }
                if !repos_ou_alarme {
                    return Err(8);
                }
                (self.mode, self.alarme) = (Mode::Home, None);
                self.home = Some(Home { cycle: 0, phase: 0, parcouru: 0.0, actifs: CYCLES[0], attente: 0.0 });
                // la réponse « ok » vient à la fin du cycle
                a.push_back(Action::Home);
            }
            "SLP" => {
                if !repos_ou_alarme {
                    return Err(8);
                }
                self.broche = 0.0;
                self.mode = Mode::Sleep;
                self.dire("[MSG:Sleeping]");
            }
            "RST=$" | "RST=*" | "RST=#" => {
                if !repos_ou_alarme {
                    return Err(8);
                }
                if s != "RST=#" {
                    self.memoire.reglages = reglages_usine();
                }
                if s != "RST=$" {
                    (self.memoire.origines, self.memoire.g28, self.memoire.g30) = Default::default();
                }
                self.dire("[MSG:Restoring defaults]");
            }
            "C" => return Err(20),
            _ if s.starts_with("J=") => {
                if !repos && self.mode != Mode::Jog {
                    return Err(if self.mode == Mode::Alarm { 9 } else { 8 });
                }
                return self.gcode(&s[2..], true);
            }
            _ => {
                let (k, v) = s.split_once('=').ok_or(3)?;
                let (k, v): (u32, f64) = (k.parse().map_err(|_| 3)?, v.parse().map_err(|_| 2)?);
                if !repos_ou_alarme {
                    return Err(8);
                }
                if v < 0.0 {
                    return Err(4);
                }
                if !self.memoire.reglages.contains_key(&k) {
                    return Err(3);
                }
                match k {
                    0 if v < 3.0 => return Err(6),
                    20 if v != 0.0 && self.r(22) == 0.0 => return Err(10),
                    22 if v == 0.0 => {
                        self.memoire.reglages.insert(20, 0.0);
                    }
                    _ => {}
                }
                self.memoire
                    .reglages
                    .insert(k, if matches!(k, 13 | 20 | 21 | 22 | 32) { (v != 0.0) as u8 as f64 } else { v });
            }
        }
        Ok(a)
    }

    /// Vrai si la position est dans la course de la machine.
    fn dans_la_course(&self, p: [f64; 3]) -> bool {
        let masque = self.r(23) as u32;
        (0..3).all(|i| {
            let course = self.r(130 + i as u32);
            let v = if masque >> i & 1 == 1 { p[i] } else { -p[i] };
            (-1e-6..=course + 1e-6).contains(&v)
        })
    }

    fn gcode_lu(&mut self, l: &str, jog: bool) -> Result<VecDeque<Action>, u8> {
        let m = mots(l)?;
        let mut a = VecDeque::new();
        let mut modal = self.modal.clone();
        let (mut machine, mut non_modal, mut mouvement_dit, mut fin, mut attendre) = (false, 0u16, false, false, false);
        let mut broche_dite = false;
        let val = |c: char| m.iter().find(|x| x.0 == c).map(|x| x.1);
        for &(c, v) in &m {
            let code = (v * 10.0).round() as i64;
            match c {
                'G' => match code {
                    0 | 10 | 20 | 30 => {
                        modal.mouvement = (code / 10) as u8;
                        mouvement_dit = true;
                    }
                    382..=385 => {
                        if jog {
                            return Err(16);
                        }
                        non_modal = code as u16;
                    }
                    800 => modal.mouvement = 80,
                    40 | 100 | 280 | 281 | 300 | 301 | 920 | 921 => {
                        if jog {
                            return Err(16);
                        }
                        non_modal = code as u16;
                    }
                    170 | 400 | 490 | 610 | 940 => {}
                    200 => modal.pouces = true,
                    210 => modal.pouces = false,
                    530 => machine = true,
                    540 | 550 | 560 | 570 | 580 | 590 if !jog => modal.wcs = ((code - 540) / 10) as usize,
                    900 => modal.absolu = true,
                    910 => modal.absolu = false,
                    431 if !jog => non_modal = 431,
                    _ => return Err(20),
                },
                'M' if !jog => match code {
                    0 | 10 => attendre = true,
                    20 | 300 => fin = true,
                    30 | 40 | 50 => {
                        modal.broche = (code / 10) as u8;
                        broche_dite = true;
                    }
                    70 | 80 | 90 => modal.arrosage = (code / 10) as u8,
                    _ => return Err(20),
                },
                'M' => return Err(16),
                'F' => modal.avance = v * if modal.pouces { 25.4 } else { 1.0 },
                'S' if !jog => {
                    modal.vitesse_broche = v;
                    broche_dite = true;
                }
                'T' if !jog => modal.outil = v as u32,
                'X' | 'Y' | 'Z' | 'I' | 'J' | 'K' | 'R' | 'P' | 'L' | 'N' => {}
                _ => return Err(if jog { 16 } else { 20 }),
            }
        }
        let unite = if modal.pouces { 25.4 } else { 1.0 };
        let mm = |c: char| val(c).map(|v| v * unite);
        let axes = AXES.map(mm);
        let des_axes = axes.iter().any(Option::is_some);
        let wco = {
            let mut w = [0, 1, 2].map(|i| self.memoire.origines[modal.wcs][i] + self.g92[i]);
            w[2] += self.tlo;
            w
        };
        let de = self.plan_pos;
        // position visée, en coordonnées de la machine
        let cible = |absolu: bool, machine: bool| -> [f64; 3] {
            [0, 1, 2].map(|i| match axes[i] {
                None => de[i],
                Some(v) if machine => v,
                Some(v) if absolu => v + wco[i],
                Some(v) => de[i] + v,
            })
        };

        if jog {
            if val('F').is_none() || !des_axes {
                return Err(22);
            }
            let but = cible(modal.absolu, machine);
            if self.r(20) != 0.0 && !self.dans_la_course(but) {
                return Err(15);
            }
            if let Some(b) = self.bloc(de, but, modal.avance, false, true) {
                self.plan_pos = but;
                a.push_back(Action::Bouger(b));
            }
            return Ok(a);
        }

        if broche_dite {
            let max = self.r(30);
            let v =
                if modal.broche == 5 { 0.0 } else { modal.vitesse_broche.min(if max > 0.0 { max } else { f64::MAX }) };
            a.extend([Action::Sync, Action::Broche(v)]);
        }
        if non_modal == 40 {
            a.extend([Action::Sync, Action::Pause(val('P').ok_or(28)?)]);
        }
        if modal.wcs != self.modal.wcs {
            a.push_back(Action::Sync);
        }
        self.modal = modal.clone();
        match non_modal {
            100 => {
                let p = val('P').unwrap_or(0.0) as usize;
                let rang = if p == 0 { modal.wcs } else { p - 1 };
                if rang > 5 {
                    return Err(29);
                }
                match val('L').map(|v| v as u32) {
                    Some(20) => {
                        for i in 0..3 {
                            if let Some(v) = axes[i] {
                                self.memoire.origines[rang][i] =
                                    de[i] - v - self.g92[i] - if i == 2 { self.tlo } else { 0.0 };
                            }
                        }
                    }
                    Some(2) => {
                        for i in 0..3 {
                            if let Some(v) = axes[i] {
                                self.memoire.origines[rang][i] = v;
                            }
                        }
                    }
                    _ => return Err(20),
                }
                a.push_back(Action::Sync);
                self.compte_wco = 0;
            }
            280 | 300 => {
                let etape = cible(modal.absolu, machine);
                let but = if non_modal == 280 { self.memoire.g28 } else { self.memoire.g30 };
                // seuls les axes nommés rentrent ; sans axe, tous
                let but = [0, 1, 2].map(|i| if des_axes && axes[i].is_none() { etape[i] } else { but[i] });
                for (d, b) in [(de, etape), (etape, but)] {
                    if let Some(b) = self.bloc(d, b, 0.0, true, false) {
                        a.push_back(Action::Bouger(b));
                    }
                }
                self.plan_pos = but;
                return self.fin_de_ligne(a, attendre, fin);
            }
            281 => self.memoire.g28 = de,
            301 => self.memoire.g30 = de,
            920 => {
                for i in 0..3 {
                    if let Some(v) = axes[i] {
                        self.g92[i] =
                            de[i] - self.memoire.origines[modal.wcs][i] - v - if i == 2 { self.tlo } else { 0.0 };
                    }
                }
                a.push_back(Action::Sync);
                self.compte_wco = 0;
            }
            921 => {
                self.g92 = [0.0; 3];
                a.push_back(Action::Sync);
                self.compte_wco = 0;
            }
            431 => {
                self.tlo = mm('Z').ok_or(20)?;
                a.push_back(Action::Sync);
                self.compte_wco = 0;
            }
            382..=385 => {
                if !des_axes {
                    return Err(26);
                }
                if modal.avance <= 0.0 {
                    return Err(22);
                }
                let but = cible(modal.absolu, machine);
                a.extend([Action::Sync, Action::Sonde(but, modal.avance, non_modal < 384, non_modal % 2 == 0)]);
                // la position d'arrivée n'est connue qu'après coup
                return self.fin_de_ligne(a, attendre, fin);
            }
            _ => {}
        }
        if !matches!(non_modal, 40 | 100 | 920 | 431) && des_axes && (mouvement_dit || modal.mouvement != 80) {
            let but = cible(modal.absolu, machine);
            let rapide = modal.mouvement == 0;
            if !rapide && modal.avance <= 0.0 {
                return Err(22);
            }
            let mut points = vec![but];
            if modal.mouvement >= 2 {
                points = self.arc(de, but, mm('I'), mm('J'), mm('R'), modal.mouvement == 2)?;
            }
            if self.r(20) != 0.0 && !points.iter().all(|p| self.dans_la_course(*p)) {
                a.push_back(Action::HorsLimites);
                return Ok(a);
            }
            let mut d = de;
            for p in points {
                if let Some(b) = self.bloc(d, p, modal.avance, rapide, false) {
                    a.push_back(Action::Bouger(b));
                }
                d = p;
            }
            self.plan_pos = but;
        }
        self.fin_de_ligne(a, attendre, fin)
    }
    fn fin_de_ligne(&mut self, mut a: VecDeque<Action>, attendre: bool, fin: bool) -> Result<VecDeque<Action>, u8> {
        if attendre {
            a.extend([Action::Sync, Action::Attendre]);
        }
        if fin {
            a.extend([Action::Sync, Action::FinProgramme]);
        }
        Ok(a)
    }

    /// Un arc dans le plan XY, découpé en petits segments selon la tolérance `$12`. Z suit en hélice.
    fn arc(
        &self,
        de: [f64; 3],
        but: [f64; 3],
        i: Option<f64>,
        j: Option<f64>,
        r: Option<f64>,
        horaire: bool,
    ) -> Result<Vec<[f64; 3]>, u8> {
        let (dx, dy) = (but[0] - de[0], but[1] - de[1]);
        let (ci, cj) = match (r, i, j) {
            (Some(r), ..) => {
                let d = dx.hypot(dy);
                if d < 1e-9 {
                    return Err(33);
                }
                let h2 = 4.0 * r * r - d * d;
                if h2 < 0.0 {
                    return Err(34);
                }
                let mut h = -h2.sqrt() / d;
                if !horaire {
                    h = -h;
                }
                if r < 0.0 {
                    h = -h;
                }
                (0.5 * (dx - dy * h), 0.5 * (dy + dx * h))
            }
            (None, None, None) => return Err(35),
            (None, i, j) => (i.unwrap_or(0.0), j.unwrap_or(0.0)),
        };
        let rayon = ci.hypot(cj);
        let (cx, cy) = (de[0] + ci, de[1] + cj);
        let rayon_fin = (but[0] - cx).hypot(but[1] - cy);
        if (rayon - rayon_fin).abs() > 0.5
            || ((rayon - rayon_fin).abs() > 0.005 && (rayon - rayon_fin).abs() > 0.001 * rayon)
        {
            return Err(33);
        }
        let a0 = (-cj).atan2(-ci);
        let mut tour = (but[1] - cy).atan2(but[0] - cx) - a0;
        // un tour complet quand le départ et l'arrivée sont au même endroit
        let plein = std::f64::consts::TAU;
        tour = if horaire { -(-tour).rem_euclid(plein) } else { tour.rem_euclid(plein) };
        if tour.abs() < 5e-7 || plein - tour.abs() < 5e-7 {
            tour = if horaire { -plein } else { plein };
        }
        let tol = self.r(12).max(1e-4);
        let corde = (tol * (2.0 * rayon - tol)).max(1e-12).sqrt();
        let n = ((0.5 * tour * rayon).abs() / corde).floor().max(1.0) as usize;
        Ok((1..=n)
            .map(|k| {
                let t = k as f64 / n as f64;
                if k == n {
                    but
                } else {
                    [
                        cx + rayon * (a0 + tour * t).cos(),
                        cy + rayon * (a0 + tour * t).sin(),
                        de[2] + (but[2] - de[2]) * t,
                    ]
                }
            })
            .collect())
    }

    // ---------- le Home ----------

    /// Z d'abord, puis X et Y ensemble. Chaque fois : approche rapide, recul, approche lente, recul.
    fn pas_home(&mut self, dt: f64) {
        let Some(mut h) = self.home.take() else { return };
        if h.attente > 0.0 {
            h.attente -= dt;
            self.home = Some(h);
            return;
        }
        let masque = self.r(23) as u32;
        let recul = self.r(27);
        let approche = h.phase % 2 == 0;
        let (allure, limite) = match h.phase {
            0 => (
                self.r(25),
                1.5 * (0..3).filter(|&i| CYCLES[h.cycle][i]).map(|i| self.r(130 + i as u32)).fold(0.0, f64::max),
            ),
            2 => (self.r(24), 5.0 * recul),
            _ => (self.r(25), recul),
        };
        let pas = allure / 60.0 * dt;
        for i in 0..3 {
            if !h.actifs[i] {
                continue;
            }
            // $23 : bit levé, le Home de cet axe est du côté négatif
            let vers_home = if masque >> i & 1 == 1 { -1.0 } else { 1.0 };
            if approche && self.entrees.limites[i] {
                h.actifs[i] = false;
                continue;
            }
            let d = pas * if approche { vers_home } else { -vers_home };
            self.mpos[i] += d;
            self.parcours[i] += d;
        }
        h.parcouru += pas;
        self.vitesse = allure / 60.0;
        let fini = if approche { !h.actifs.contains(&true) } else { h.parcouru >= recul };
        if !fini && approche && h.parcouru > limite {
            self.vitesse = 0.0;
            self.arret_brutal = true;
            self.en_cours = None;
            self.plan_pos = self.mpos;
            return self.alarmer(9, false);
        }
        if fini {
            if !approche && (0..3).any(|i| CYCLES[h.cycle][i] && self.entrees.limites[i]) {
                self.vitesse = 0.0;
                self.en_cours = None;
                self.plan_pos = self.mpos;
                return self.alarmer(8, false);
            }
            (h.phase, h.parcouru, h.actifs, h.attente) = (h.phase + 1, 0.0, CYCLES[h.cycle], self.r(26) / 1000.0);
            if h.phase == 4 {
                for i in (0..3).filter(|&i| CYCLES[h.cycle][i]) {
                    self.mpos[i] = 0.0;
                }
                (h.cycle, h.phase) = (h.cycle + 1, 0);
                if h.cycle == CYCLES.len() {
                    self.vitesse = 0.0;
                    self.plan_pos = self.mpos;
                    self.mode = Mode::Idle;
                    return;
                }
                h.actifs = CYCLES[h.cycle];
            }
        }
        self.home = Some(h);
    }

    // ---------- le rapport d'état ----------

    fn rapport(&mut self) -> String {
        let etat = match self.mode {
            Mode::Idle => "Idle".to_string(),
            Mode::Run => "Run".into(),
            Mode::Hold => format!("Hold:{}", !self.hold_fini as u8),
            Mode::Jog => "Jog".into(),
            Mode::Alarm => "Alarm".into(),
            Mode::Home => "Home".into(),
            Mode::Sleep => "Sleep".into(),
        };
        let f = |v: [f64; 3]| format!("{:.3},{:.3},{:.3}", v[0], v[1], v[2]);
        let wco = self.decalage();
        let options = self.r(10) as u32;
        let mut s = if options & 1 == 1 {
            format!("<{etat}|MPos:{}", f(self.mpos))
        } else {
            format!("<{etat}|WPos:{}", f([0, 1, 2].map(|i| self.mpos[i] - wco[i])))
        };
        if options & 2 == 2 {
            s += &format!("|Bf:{},{}", BLOCS - self.plan.len().min(BLOCS), self.place_rx());
        }
        s += &format!("|FS:{:.0},{:.0}", self.vitesse * 60.0, self.broche * self.correction[2] / 100.0);
        let broches: String = AXES
            .iter()
            .zip(self.entrees.limites)
            .filter(|x| x.1)
            .map(|x| *x.0)
            .chain(self.entrees.palpeur.then_some('P'))
            .collect();
        if !broches.is_empty() {
            s += &format!("|Pn:{broches}");
        }
        if self.compte_wco == 0 {
            self.compte_wco = if self.en_mouvement() { 30 } else { 10 };
            if self.compte_ov == 0 {
                self.compte_ov = 1;
            }
            s += &format!("|WCO:{}", f(wco));
        } else {
            self.compte_wco -= 1;
            if self.compte_ov == 1 {
                self.compte_ov = if self.en_mouvement() { 20 } else { 10 };
                s += &format!("|Ov:{:.0},{:.0},{:.0}", self.correction[0], self.correction[1], self.correction[2]);
                if self.broche > 0.0 || self.modal.arrosage != 9 {
                    s += &format!(
                        "|A:{}{}",
                        if self.broche > 0.0 {
                            if self.modal.broche == 4 {
                                "C"
                            } else {
                                "S"
                            }
                        } else {
                            ""
                        },
                        match self.modal.arrosage {
                            7 => "M",
                            8 => "F",
                            _ => "",
                        }
                    );
                }
            } else if self.compte_ov > 1 {
                self.compte_ov -= 1;
            }
        }
        s + ">"
    }
}

fn sans_commentaire(l: &str) -> String {
    let (mut r, mut dedans) = (String::new(), false);
    for c in l.chars() {
        match c {
            '(' => dedans = true,
            ')' => dedans = false,
            ';' => break,
            _ if dedans => {}
            c => r.push(c),
        }
    }
    r
}

/// Les mots d'une ligne sans espaces : une lettre, puis un nombre.
pub(super) fn mots(l: &str) -> Result<Vec<(char, f64)>, u8> {
    let mut r = Vec::new();
    let mut reste = l;
    while let Some(c) = reste.chars().next() {
        if !c.is_ascii_uppercase() {
            return Err(1);
        }
        let fin = reste[1..].find(|c: char| c.is_ascii_uppercase()).map_or(reste.len(), |i| i + 1);
        r.push((c, reste[1..fin].parse::<f64>().map_err(|_| 2)?));
        reste = &reste[fin..];
    }
    Ok(r)
}

#[cfg(test)]
mod essais {
    use super::*;

    /// Une carte dont les capteurs de Home sont à 3 mm au-delà du départ, sur chaque axe.
    struct Banc {
        g: Grbl,
        /// Vraie position des axes, dans le repère d'un Home réussi.
        vrai: [f64; 3],
        lu: Vec<String>,
        t: f64,
    }
    impl Banc {
        fn neuf() -> Self {
            Banc { g: Grbl::allumer(Memoire::default()), vrai: [20.0, -30.0, -10.0], lu: vec![], t: 0.0 }
        }
        fn prete() -> Self {
            let mut b = Banc::neuf();
            b.envoyer("$H");
            b.jusqu_a(60.0, |b| b.g.mode == Mode::Idle);
            assert_eq!(b.g.mode, Mode::Idle);
            b.pas();
            b.lu.clear();
            b
        }
        fn envoyer(&mut self, l: &str) {
            self.g.recevoir(format!("{l}\n").as_bytes());
        }
        fn pas(&mut self) {
            // capteurs : X à gauche et à 297 mm, Y au fond, Z en haut ; 2 mm de recul après le Home
            self.g.entrees.limites =
                [self.vrai[0] <= -2.0 || self.vrai[0] >= 297.0, self.vrai[1] >= 2.0, self.vrai[2] >= 2.0];
            self.g.avancer(0.001);
            let d = std::mem::take(&mut self.g.parcours);
            for i in 0..3 {
                self.vrai[i] += d[i];
            }
            self.lu.extend(self.g.lire());
            self.t += 0.001;
        }
        fn jusqu_a(&mut self, max: f64, mut f: impl FnMut(&mut Banc) -> bool) -> bool {
            let fin = self.t + max;
            while self.t < fin {
                self.pas();
                if f(self) {
                    return true;
                }
            }
            false
        }
        fn repos(&mut self) {
            assert!(
                self.jusqu_a(120.0, |b| b.g.mode == Mode::Idle && b.g.en_cours.is_none() && b.g.lignes.is_empty()),
                "{:?}",
                self.g.mode
            );
        }
        fn etat(&mut self) -> String {
            self.g.recevoir(b"?");
            self.pas();
            self.lu.iter().rev().find(|l| l.starts_with('<')).cloned().unwrap()
        }
    }

    #[test]
    fn allumage_et_home() {
        let mut b = Banc::neuf();
        assert_eq!(b.g.lire()[1..], ["Grbl 1.1f ['$' for help]", "[MSG:'$H'|'$X' to unlock]"]);
        b.envoyer("G0 X1");
        b.pas();
        assert_eq!(b.lu, ["error:9"]);
        b.envoyer("$H");
        // pendant le Home, la carte ne répond pas aux demandes d'état
        b.g.recevoir(b"?");
        assert!(!b.jusqu_a(2.0, |b| b.lu.iter().any(|l| l.starts_with('<'))));
        assert!(b.jusqu_a(60.0, |b| b.g.mode == Mode::Idle));
        b.pas();
        assert!(
            b.lu.contains(&"ok".to_string())
                && b.lu.iter().any(|l| l.starts_with("<Idle|MPos:0.000,0.000,0.000|Bf:15,128|FS:0,0|WCO:")),
            "{:?}",
            b.lu
        );
        // le Home laisse chaque axe à 2 mm ($27) de son capteur
        for i in 0..3 {
            assert!(b.vrai[i].abs() < 0.05, "{:?}", b.vrai);
        }
    }

    #[test]
    fn deplacements_et_limites() {
        let mut b = Banc::prete();
        b.envoyer("G90 G0 X100 Y-50");
        b.envoyer("G1 Z-5 F600");
        b.repos();
        assert_eq!(b.g.mpos, [100.0, -50.0, -5.0]);
        // Z ne dépasse pas 100 mm/min ($112) : 5 mm prennent au moins 3 s
        assert!(b.t > 3.0);
        assert_eq!(b.lu.iter().filter(|l| *l == "ok").count(), 2);
        // un jog hors de la course est refusé sans alarme
        b.envoyer("$J=G21G91Y60F1000");
        b.pas();
        assert_eq!(b.lu.last().unwrap(), "error:15");
        // un mouvement de programme hors de la course met la carte en alarme 2, jusqu'à la remise à zéro
        b.envoyer("G0 X400");
        b.jusqu_a(1.0, |b| b.g.alarme() == Some(2));
        assert!(b.lu.contains(&"[MSG:Reset to continue]".to_string()));
        b.g.recevoir(&[0x18]);
        b.envoyer("$X");
        b.pas();
        assert_eq!((b.g.mode, b.g.mpos), (Mode::Idle, [100.0, -50.0, -5.0]));
    }

    #[test]
    fn pause_reprise_et_arret() {
        let mut b = Banc::prete();
        b.envoyer("G1 X200 F1200");
        b.jusqu_a(5.0, |b| b.g.mpos[0] > 50.0);
        b.g.recevoir(b"!");
        assert!(b.etat().starts_with("<Hold:1"));
        b.jusqu_a(5.0, |b| b.g.vitesse == 0.0);
        assert!(b.etat().starts_with("<Hold:0"));
        // arrêt propre : la position reste bonne et il n'y a pas d'alarme
        let ici = b.g.mpos;
        b.g.recevoir(&[0x18]);
        b.pas();
        assert_eq!((b.g.mode, b.g.mpos, b.g.arret_brutal), (Mode::Idle, ici, false));
        // remise à zéro en plein mouvement : alarme 3
        b.envoyer("G1 X10 F1200");
        b.jusqu_a(5.0, |b| b.g.vitesse > 15.0);
        b.g.recevoir(&[0x18]);
        b.pas();
        assert!(b.lu.contains(&"ALARM:3".to_string()) && b.g.arret_brutal && b.g.mode == Mode::Alarm);
        // reprise après une vraie pause
        b.envoyer("$X");
        b.envoyer("G1 X100 F1200");
        b.jusqu_a(5.0, |b| b.g.vitesse > 15.0);
        b.g.recevoir(b"!");
        b.jusqu_a(5.0, |b| b.g.vitesse == 0.0);
        b.g.recevoir(b"~");
        b.repos();
        assert_eq!(b.g.mpos[0], 100.0);
    }

    #[test]
    fn jog_et_annulation() {
        let mut b = Banc::prete();
        for _ in 0..3 {
            b.envoyer("$J=G21G91X50F1500");
        }
        b.jusqu_a(1.0, |b| b.g.mode == Mode::Jog);
        assert!(b.etat().starts_with("<Jog"));
        b.jusqu_a(5.0, |b| b.g.mpos[0] > 60.0);
        b.g.recevoir(&[0x85]);
        b.repos();
        // la file est vidée : la machine s'arrête là, sans alarme
        assert!(b.g.mpos[0] < 90.0 && b.g.alarme().is_none(), "{:?}", b.g.mpos);
        // du G-code pendant un jog est refusé
        b.envoyer("$J=G21G91X50F1500");
        b.envoyer("G0 X0");
        b.repos();
        assert!(b.lu.contains(&"error:8".to_string()));
    }

    /// Le tour d'une zone envoyé d'avance ne s'arrête pas aux angles ouverts, et s'arrête presque aux angles droits.
    #[test]
    fn enchainement() {
        let mut b = Banc::prete();
        b.envoyer("G1 X50 F1500");
        b.envoyer("G1 X100 Y-0.5");
        b.envoyer("G1 X100 Y-60");
        let (mut lent_en_ligne, mut lent_au_coin) = (f64::MAX, f64::MAX);
        b.jusqu_a(30.0, |b| {
            let p = b.g.mpos;
            if (45.0..55.0).contains(&p[0]) {
                lent_en_ligne = lent_en_ligne.min(b.g.vitesse);
            }
            if p[0] > 99.0 && p[1] > -3.0 {
                lent_au_coin = lent_au_coin.min(b.g.vitesse);
            }
            b.g.mode == Mode::Idle && p[1] < -59.0
        });
        assert!(lent_en_ligne > 15.0, "{lent_en_ligne}");
        assert!(lent_au_coin < 5.0, "{lent_au_coin}");
    }

    #[test]
    fn arcs_et_origine() {
        let mut b = Banc::prete();
        b.envoyer("G0 X50 Y-50");
        b.envoyer("G10 L20 P0 X0 Y0 Z0");
        b.envoyer("G2 X0 Y0 I10 J0 F800");
        let mut loin: f64 = 0.0;
        b.jusqu_a(60.0, |b| {
            loin = loin.max(b.g.mpos[0]);
            b.g.mode == Mode::Idle && b.g.en_cours.is_none() && b.g.lignes.is_empty()
        });
        assert!((loin - 70.0).abs() < 0.01, "{loin} {:?}", b.lu);
        assert!(b.etat().contains("WCO:50.000,-50.000,0.000"));
        b.envoyer("$#");
        b.pas();
        assert!(b.lu.contains(&"[G54:50.000,-50.000,0.000]".to_string()));
        b.envoyer("G3 X5 Y5 I1 J0");
        b.pas();
        assert_eq!(b.lu.last().unwrap(), "error:33");
    }

    #[test]
    fn palpage() {
        let mut b = Banc::prete();
        // sans contact au bout de la course demandée : alarme 5
        b.envoyer("G91");
        b.envoyer("G38.2 Z-3 F100");
        b.repos_ou_alarme();
        assert_eq!(b.g.alarme(), Some(5));
        b.envoyer("$X");
        // le contact se ferme à Z -7 : la carte note cet endroit et s'arrête juste après
        b.envoyer("G38.2 Z-10 F100");
        b.jusqu_a(30.0, |b| {
            b.g.entrees.palpeur = b.g.mpos[2] <= -7.0;
            b.g.mode == Mode::Idle && b.g.en_cours.is_none() && b.g.lignes.is_empty()
        });
        let l = b.lu.iter().find(|l| l.starts_with("[PRB")).unwrap();
        assert!(l.starts_with("[PRB:0.000,0.000,-7.00") && l.ends_with(":1]"), "{l}");
        assert!((-7.1..-7.0).contains(&b.g.mpos[2]), "{:?}", b.g.mpos);
        // contact déjà fermé avant de partir : alarme 4
        b.envoyer("G38.2 Z-1 F100");
        b.repos_ou_alarme();
        assert_eq!(b.g.alarme(), Some(4));
    }

    #[test]
    fn capteur_en_plein_mouvement() {
        let mut b = Banc::prete();
        b.envoyer("$130=400");
        b.envoyer("G1 X300 F1500");
        // un capteur à l'autre bout, à 297 mm
        b.jusqu_a(60.0, |b| b.g.alarme().is_some());
        assert!((297.0..297.1).contains(&b.vrai[0]), "{:?}", b.vrai);
        assert!(b.lu.contains(&"ALARM:1".to_string()) && b.g.arret_brutal);
        assert_eq!(b.g.mode, Mode::Alarm);
    }

    #[test]
    fn reglages() {
        let mut b = Banc::prete();
        for (l, r) in [
            ("$132=74.5", "ok"),
            ("$0=1", "error:6"),
            ("$999=1", "error:3"),
            ("$130=-1", "error:4"),
            ("G1 X5", "error:22"),
            ("G7", "error:20"),
            ("$22=0", "ok"),
        ] {
            b.envoyer(l);
            b.pas();
            assert_eq!(b.lu.last().unwrap(), r, "{l}");
        }
        // sans Home, plus de limites logicielles
        assert_eq!((b.g.r(132), b.g.r(20)), (74.5, 0.0));
        b.lu.clear();
        b.envoyer("$$");
        b.pas();
        assert!(b.lu.contains(&"$132=74.500".to_string()) && b.lu.contains(&"$23=1".to_string()) && b.lu.len() == 35);
        // la mémoire survit à une coupure de courant
        let g = Grbl::allumer(b.g.memoire.clone());
        assert_eq!((g.r(132), g.mode), (74.5, Mode::Idle));
    }

    #[test]
    fn tampon_de_reception() {
        let mut b = Banc::prete();
        b.g.recevoir(b"!");
        b.pas();
        // en pause, les lignes s'entassent ; au-delà de 128 octets elles sont perdues
        for _ in 0..20 {
            b.envoyer("G1 X10 F100");
        }
        assert_eq!(b.g.place_rx(), 0);
        assert_eq!(b.g.lignes.len(), 11);
    }

    impl Banc {
        fn repos_ou_alarme(&mut self) {
            self.jusqu_a(60.0, |b| {
                matches!(b.g.mode, Mode::Idle | Mode::Alarm) && b.g.en_cours.is_none() && b.g.lignes.is_empty()
            });
        }
    }
}
