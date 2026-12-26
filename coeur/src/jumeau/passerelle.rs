//! Un faux gSender : il reçoit les commandes de l'écran et lui renvoie les mêmes événements que gSender 1.6.6.
//!
//! Il ne parle à la carte simulée que par son « câble série » : des octets dans un sens, des lignes dans l'autre.
//! Les délais, l'ordre des messages et les deux façons d'envoyer (une ligne à la fois pour les commandes, tampon
//! compté pour un fichier) suivent `GrblController.js` de gSender 1.6.6.

use super::Ecran;
use serde_json::{json, Map, Value};
use std::collections::VecDeque;

/// Le seul port série du jumeau. Le nom ressemble à celui de la vraie CNC, mais rien n'est ouvert sur l'ordinateur.
pub const PORT: &str = "/dev/ttyUSB0";
/// Octets que gSender s'autorise dans le tampon de la carte pendant un fichier.
const TAMPON: usize = 120;
/// gSender interroge la carte et publie son état quatre fois par seconde.
const PERIODE: f64 = 0.25;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Flux {
    Idle,
    Running,
    Paused,
}
impl Flux {
    fn nom(self) -> &'static str {
        match self {
            Flux::Idle => "idle",
            Flux::Running => "running",
            Flux::Paused => "paused",
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
enum Plus {
    Ecrire(Vec<u8>),
    Reprendre,
}

#[derive(Default)]
struct Envoi {
    nom: String,
    lignes: Vec<String>,
    envoye: usize,
    recu: usize,
    en_vol: VecDeque<usize>,
    tenu: bool,
    raison: Value,
    debut: f64,
    fin: f64,
    change: bool,
}

pub struct Passerelle {
    ouvert: bool,
    /// La carte a parlé au moins une fois depuis l'ouverture.
    prete: bool,
    reglages_demandes: bool,
    statut: Map<String, Value>,
    publie: Value,
    reglages: Map<String, Value>,
    reglages_publies: usize,
    reglages_changes: bool,
    commandes: VecDeque<String>,
    commande_en_vol: bool,
    envoi: Envoi,
    flux: Flux,
    attente_etat: Option<f64>,
    home_lance: bool,
    home_dit: bool,
    fin_envoi: Option<f64>,
    plus_tard: Vec<(f64, Plus)>,
    horloge: f64,
    prochain: f64,
    /// Octets à mettre sur le câble.
    pub vers_carte: Vec<u8>,
    /// Ce qui passe sur le câble, pour la console du jumeau : vrai = vers la carte.
    pub console: Vec<(bool, String)>,
}

impl Default for Passerelle {
    fn default() -> Self {
        Passerelle {
            ouvert: false,
            prete: false,
            reglages_demandes: false,
            statut: Map::new(),
            publie: Value::Null,
            reglages: Map::new(),
            reglages_publies: 0,
            reglages_changes: false,
            commandes: VecDeque::new(),
            commande_en_vol: false,
            envoi: Envoi::default(),
            flux: Flux::Idle,
            attente_etat: None,
            home_lance: false,
            home_dit: false,
            fin_envoi: None,
            plus_tard: vec![],
            horloge: 0.0,
            prochain: 0.0,
            vers_carte: vec![],
            console: vec![],
        }
    }
}

/// Heure de gSender, en ms : seuls les écarts comptent.
fn ms(t: f64) -> f64 {
    (1.7e12 + t * 1000.0).round()
}

impl Passerelle {
    pub fn ouvert(&self) -> bool {
        self.ouvert
    }
    fn ecrire(&mut self, o: &[u8]) {
        self.vers_carte.extend(o);
    }
    fn ecrire_ligne(&mut self, l: &str) {
        self.console.push((true, l.to_string()));
        self.ecrire(format!("{l}\n").as_bytes());
    }
    fn actif(&self) -> &str {
        self.statut.get("activeState").and_then(Value::as_str).unwrap_or("")
    }

    // ---------- le port ----------

    /// Ce que gSender répond à « list » : les cartes de CNC reconnues, puis les autres ports.
    pub fn lister(&self, p: &mut dyn Ecran, branchee: bool) {
        let cnc =
            if branchee { json!([{"port": PORT, "manufacturer": "1a86", "inuse": self.ouvert}]) } else { json!([]) };
        p.emettre("serialport:list", &[cnc, json!([{"port": "/dev/ttyAMA0"}]), json!([])]);
    }
    /// Ouvre le port de la CNC, comme le bouton Connect de gSender. Sans effet si le câble n'est pas branché.
    pub fn ouvrir(&mut self, p: &mut dyn Ecran) {
        *self = Passerelle {
            ouvert: true,
            horloge: self.horloge,
            console: std::mem::take(&mut self.console),
            ..Default::default()
        };
        self.prochain = self.horloge;
        p.brancher(Some(PORT));
        p.emettre(
            "serialport:open",
            &[json!({"port": PORT, "baudrate": 115200, "controllerType": "Grbl", "inuse": true})],
        );
    }
    /// Le câble a été retiré, ou la liaison est tombée.
    pub fn fermer(&mut self, p: &mut dyn Ecran) {
        if !self.ouvert {
            return;
        }
        *self = Passerelle { horloge: self.horloge, console: std::mem::take(&mut self.console), ..Default::default() };
        p.emettre("serialport:close", &[json!({"port": PORT, "inuse": false})]);
        p.brancher(None);
    }

    // ---------- ce que l'écran demande ----------

    /// `branchee` : le câble USB de la CNC est dans l'ordinateur. Rend vrai si le port vient d'être ouvert.
    pub fn trame(&mut self, v: &Value, p: &mut dyn Ecran, branchee: bool) -> bool {
        let texte = |i: usize| v[i].as_str().unwrap_or("");
        match texte(0) {
            "list" => self.lister(p, branchee),
            "open" => {
                if texte(1) == PORT && branchee && !self.ouvert {
                    self.ouvrir(p);
                    p.connexion_finie("[null]");
                    return true;
                }
                if !self.ouvert {
                    p.connexion_finie("[{\"message\":\"Error opening serial port\"}]");
                }
            }
            "ecran:fichier" => {
                // l'écran charge un fichier : gSender le garde et le redit à tous ses écrans
                let lignes: Vec<String> = texte(2).lines().map(str::to_string).collect();
                if self.flux == Flux::Idle {
                    self.envoi = Envoi { nom: texte(1).to_string(), lignes, ..Default::default() };
                    p.emettre("file:load", &[v[2].clone(), json!(texte(2).len()), v[1].clone()]);
                }
            }
            "file:fetch" => {
                if !self.envoi.lignes.is_empty() {
                    p.emettre("file:load", &[json!(self.envoi.lignes.join("\n")), json!(0), json!(self.envoi.nom)]);
                }
            }
            "command" if self.ouvert && texte(1) == PORT => self.commande(texte(2), &v[3], p),
            _ => {}
        }
        false
    }

    fn commande(&mut self, nom: &str, arg: &Value, p: &mut dyn Ecran) {
        match nom {
            "gcode" => {
                let lignes: Vec<&str> = match arg {
                    Value::Array(a) => a.iter().filter_map(Value::as_str).collect(),
                    x => vec![x.as_str().unwrap_or("")],
                };
                self.commandes.extend(
                    lignes.iter().flat_map(|l| l.lines()).map(str::trim).filter(|l| !l.is_empty()).map(str::to_string),
                );
                self.nourrir();
            }
            "homing" => {
                (self.home_lance, self.attente_etat) = (true, None);
                self.ecrire_ligne("$H");
                self.statut.insert("activeState".into(), json!("Home"));
                self.publier(p, true);
            }
            "unlock" => {
                self.vider_commandes();
                self.ecrire_ligne("$X");
            }
            "reset" => {
                self.arreter(p);
                self.vider_commandes();
                self.console.push((true, "ctrl-x".into()));
                self.ecrire(&[0x18]);
            }
            "statusreport" => self.ecrire(b"?"),
            "jog:cancel" => {
                self.console.push((true, "0x85".into()));
                self.ecrire(&[0x85]);
            }
            "feedhold" => self.ecrire(b"!"),
            "cyclestart" => self.ecrire(b"~"),
            "gcode:start" => {
                if self.envoi.lignes.is_empty() || self.flux != Flux::Idle {
                    return;
                }
                self.vider_commandes();
                let e = &mut self.envoi;
                (e.envoye, e.recu, e.tenu, e.raison, e.debut, e.fin, e.change) =
                    (0, 0, false, Value::Null, ms(self.horloge), 0.0, true);
                e.en_vol.clear();
                self.fin_envoi = None;
                self.changer_flux(Flux::Running, p);
                self.envoyer(p);
            }
            "gcode:pause" => {
                if self.flux == Flux::Running {
                    self.suspendre(Value::Null, p);
                    self.plus_tard.push((self.horloge + 0.1, Plus::Ecrire(vec![b'!'])));
                }
            }
            "gcode:resume" => {
                self.ecrire(b"~");
                self.plus_tard.push((self.horloge + 1.0, Plus::Reprendre));
            }
            "gcode:stop" => {
                self.arreter(p);
                if arg["force"] == true {
                    if self.actif() == "Run" {
                        self.ecrire(b"!");
                    }
                    self.plus_tard.push((self.horloge + 0.7, Plus::Ecrire(vec![0x18])));
                }
            }
            _ => {}
        }
    }

    fn vider_commandes(&mut self) {
        self.commandes.clear();
        self.commande_en_vol = false;
    }
    fn changer_flux(&mut self, f: Flux, p: &mut dyn Ecran) {
        if self.flux != f {
            self.flux = f;
            p.emettre("workflow:state", &[json!(f.nom())]);
        }
    }
    fn suspendre(&mut self, raison: Value, p: &mut dyn Ecran) {
        if self.flux == Flux::Running {
            (self.envoi.tenu, self.envoi.raison, self.envoi.change) = (true, raison, true);
            self.changer_flux(Flux::Paused, p);
        }
    }
    fn arreter(&mut self, p: &mut dyn Ecran) {
        self.plus_tard.retain(|x| x.1 != Plus::Reprendre);
        self.fin_envoi = None;
        if self.flux != Flux::Idle {
            self.changer_flux(Flux::Idle, p);
            self.vider_commandes();
            let e = &mut self.envoi;
            (e.envoye, e.recu, e.tenu, e.raison, e.change) = (0, 0, false, Value::Null, true);
            e.en_vol.clear();
        }
    }

    /// Les commandes passent une par une : la suivante part quand la carte a répondu.
    fn nourrir(&mut self) {
        if self.commande_en_vol || self.flux == Flux::Running {
            return;
        }
        if let Some(l) = self.commandes.pop_front() {
            self.commande_en_vol = true;
            self.ecrire_ligne(&l);
        }
    }
    /// Le fichier part d'avance, tant que le tampon de la carte peut le recevoir.
    fn envoyer(&mut self, p: &mut dyn Ecran) {
        while self.flux == Flux::Running && !self.envoi.tenu && self.envoi.envoye < self.envoi.lignes.len() {
            let brut = self.envoi.lignes[self.envoi.envoye].clone();
            let l = brut.split(';').next().unwrap_or("").trim().to_string();
            if l.is_empty() || l.starts_with('%') {
                // rien à envoyer : la ligne est comptée tout de suite
                self.envoi.envoye += 1;
                self.envoi.recu += 1;
                self.envoi.change = true;
                continue;
            }
            let pleine = self.envoi.en_vol.iter().sum::<usize>() + l.len() + 1 > TAMPON;
            if pleine && !self.envoi.en_vol.is_empty() {
                break;
            }
            self.envoi.envoye += 1;
            self.envoi.en_vol.push_back(l.len() + 1);
            self.envoi.change = true;
            let arret = super::grbl::mots(&l.to_uppercase().replace(' ', "")).ok().and_then(|m| {
                m.iter().find(|x| x.0 == 'M' && [0.0, 1.0, 6.0].contains(&x.1)).map(|x| format!("M{}", x.1))
            });
            if let Some(m) = arret {
                // gSender garde ces arrêts pour lui : la carte reçoit la ligne en commentaire
                self.ecrire_ligne(&format!("({l})"));
                *self.envoi.en_vol.back_mut().unwrap() = l.len() + 3;
                self.suspendre(json!({"data": m}), p);
                break;
            }
            self.ecrire_ligne(&l);
        }
        if self.envoi.fin == 0.0 && self.envoi.recu >= self.envoi.lignes.len() && self.flux != Flux::Idle {
            self.envoi.fin = ms(self.horloge);
            self.envoi.change = true;
            self.fin_envoi = Some(self.horloge);
        }
    }
    fn dire_envoi(&mut self, p: &mut dyn Ecran) {
        let e = &mut self.envoi;
        e.change = false;
        let maintenant = if e.fin > 0.0 { e.fin } else { ms(self.horloge) };
        let ecoule = (maintenant - e.debut).max(0.0);
        let total = e.lignes.len();
        let restant =
            if e.recu > 0 && e.fin == 0.0 { ecoule / 1000.0 * (total - e.recu) as f64 / e.recu as f64 } else { 0.0 };
        p.emettre("sender:status", &[json!({"sp": 1, "hold": e.tenu, "holdReason": e.raison, "name": e.nom, "size": e.lignes.iter().map(|l| l.len() + 1).sum::<usize>(), "total": total, "sent": e.envoye, "received": e.recu, "startTime": e.debut, "finishTime": e.fin, "elapsedTime": ecoule, "timeRunning": ecoule, "remainingTime": restant, "estimatedTime": 0})]);
    }

    // ---------- ce que la carte répond ----------

    pub fn ligne(&mut self, l: &str, p: &mut dyn Ecran) {
        if !self.ouvert {
            return;
        }
        if !l.starts_with('<') {
            self.console.push((false, l.to_string()));
        }
        self.prete = true;
        if let Some(r) = l.strip_prefix('<').and_then(|r| r.strip_suffix('>')) {
            self.lire_etat(r);
            self.attente_etat = None;
            if std::mem::take(&mut self.home_lance) && !std::mem::replace(&mut self.home_dit, true) {
                p.emettre("homing:has-homed", &[json!(true)]);
            }
        } else if l == "ok" {
            p.emettre("serialport:read", &[json!(l)]);
            self.acquitter(p);
        } else if let Some(code) = l.strip_prefix("error:") {
            p.emettre("error", &[json!({"type": "ERROR", "code": code, "description": "", "line": "", "lineNumber": "", "origin": if self.flux == Flux::Idle { "Feeder" } else { self.envoi.nom.as_str() }, "controller": "Grbl"})]);
            p.emettre("serialport:read", &[json!(format!("error:{code}"))]);
            if self.flux != Flux::Idle && !self.envoi.en_vol.is_empty() {
                self.suspendre(json!({"err": format!("error:{code}")}), p);
            }
            self.acquitter(p);
        } else if let Some(code) = l.strip_prefix("ALARM:") {
            self.alarme(json!(code.parse::<u32>().unwrap_or(0)), p);
        } else if l == "[MSG:'$H'|'$X' to unlock]" {
            self.alarme(json!("Homing"), p);
        } else if l.starts_with("Grbl ") {
            p.emettre("serialport:read", &[json!(l)]);
            // la carte vient de redémarrer : rien de ce qui était en route n'attend plus de réponse
            self.commande_en_vol = false;
            self.envoi.en_vol.clear();
            self.attente_etat = None;
            if !std::mem::replace(&mut self.reglages_demandes, true) {
                self.ecrire_ligne("$$");
            }
        } else if let Some((k, v)) = l.strip_prefix('$').and_then(|r| r.split_once('=')) {
            self.reglages.insert(format!("${k}"), json!(v));
            self.reglages_changes = true;
            p.emettre("serialport:read", &[json!(l)]);
        } else if !l.is_empty() {
            p.emettre("serialport:read", &[json!(l)]);
        }
    }
    fn alarme(&mut self, code: Value, p: &mut dyn Ecran) {
        p.emettre("serialport:read", &[json!(format!("ALARM:{}", code.as_str().map_or(code.to_string(), Into::into)))]);
        p.emettre("error", &[json!({"type": "ALARM", "code": code, "description": "", "line": "", "lineNumber": "", "origin": "", "controller": "Grbl"})]);
        self.statut.insert("activeState".into(), json!("Alarm"));
        self.statut.insert("alarmCode".into(), code);
        self.publier(p, true);
    }
    fn acquitter(&mut self, p: &mut dyn Ecran) {
        if self.flux != Flux::Idle && self.envoi.en_vol.pop_front().is_some() {
            self.envoi.recu += 1;
            self.envoi.change = true;
            self.envoyer(p);
        } else {
            self.commande_en_vol = false;
            self.nourrir();
        }
    }

    fn lire_etat(&mut self, r: &str) {
        let mut champs = r.split('|');
        let (etat, sous) =
            champs.next().unwrap_or("").split_once(':').unwrap_or((r.split('|').next().unwrap_or(""), "0"));
        let s = &mut self.statut;
        if etat != "Alarm" {
            s.remove("alarmCode");
        }
        s.insert("activeState".into(), json!(etat));
        s.insert("subState".into(), json!(sous.parse::<i64>().unwrap_or(0)));
        let xyz = |v: &str| {
            let mut n = v.split(',');
            let mut un = || n.next().unwrap_or("0.000").to_string();
            json!({"x": un(), "y": un(), "z": un()})
        };
        let mut broches = Map::new();
        for c in champs {
            let Some((nom, v)) = c.split_once(':') else { continue };
            match nom {
                "MPos" => drop(s.insert("mpos".into(), xyz(v))),
                "WPos" => drop(s.insert("wpos".into(), xyz(v))),
                "WCO" => drop(s.insert("wco".into(), xyz(v))),
                "FS" => {
                    let mut n = v.split(',').map(|x| x.parse::<f64>().unwrap_or(0.0));
                    s.insert("feedrate".into(), json!(n.next()));
                    s.insert("spindle".into(), json!(n.next()));
                }
                "Bf" => {
                    let mut n = v.split(',').map(|x| x.parse::<u32>().unwrap_or(0));
                    s.insert("buf".into(), json!({"planner": n.next(), "rx": n.next()}));
                }
                "Ov" => drop(s.insert(
                    "ov".into(),
                    json!(v.split(',').map(|x| x.parse::<u32>().unwrap_or(100)).collect::<Vec<_>>()),
                )),
                "Pn" => broches = v.chars().map(|c| (c.to_string(), json!(true))).collect(),
                _ => {}
            }
        }
        s.insert("probeActive".into(), json!(broches.contains_key("P")));
        s.insert("pinState".into(), Value::Object(broches));
        // gSender calcule la position de travail : position de la machine moins le décalage
        let lire = |s: &Map<String, Value>, c: &str, a: &str| {
            s.get(c).and_then(|v| v[a].as_str()).and_then(|t| t.parse::<f64>().ok())
        };
        if s.contains_key("mpos") && s.contains_key("wco") {
            let w: Map<String, Value> = ["x", "y", "z"]
                .iter()
                .map(|a| {
                    (
                        a.to_string(),
                        json!(format!("{:.3}", lire(s, "mpos", a).unwrap_or(0.0) - lire(s, "wco", a).unwrap_or(0.0))),
                    )
                })
                .collect();
            s.insert("wpos".into(), Value::Object(w));
        }
    }
    fn publier(&mut self, p: &mut dyn Ecran, force: bool) {
        let v = json!({"status": self.statut, "parserstate": {"modal": {}}});
        if force || v != self.publie {
            self.publie = v.clone();
            p.emettre("controller:state", &[json!("Grbl"), v]);
        }
    }

    // ---------- le temps ----------

    pub fn avancer(&mut self, dt: f64, p: &mut dyn Ecran) {
        self.horloge += dt;
        if !self.ouvert {
            return;
        }
        let t = self.horloge;
        let (dus, reste): (Vec<_>, Vec<_>) = std::mem::take(&mut self.plus_tard).into_iter().partition(|x| x.0 <= t);
        self.plus_tard = reste;
        for (_, quoi) in dus {
            match quoi {
                Plus::Ecrire(o) => {
                    if o == [0x18] {
                        self.console.push((true, "ctrl-x".into()));
                    }
                    self.ecrire(&o)
                }
                Plus::Reprendre => {
                    if self.flux == Flux::Paused {
                        (self.envoi.tenu, self.envoi.raison, self.envoi.change) = (false, Value::Null, true);
                        self.changer_flux(Flux::Running, p);
                        self.envoyer(p);
                    }
                }
            }
        }
        if t < self.prochain {
            return;
        }
        self.prochain = t + PERIODE;
        if self.envoi.change {
            self.dire_envoi(p);
        }
        if self.reglages_changes && self.reglages.len() == self.reglages_publies {
            // la liste ne grandit plus : elle est complète
            self.reglages_changes = false;
            p.emettre("controller:settings", &[json!("Grbl"), json!({"settings": self.reglages})]);
        }
        self.reglages_publies = self.reglages.len();
        self.publier(p, false);
        if !self.prete {
            return;
        }
        // une question à la fois ; sans réponse au bout de 5 s, gSender repose la question
        if self.attente_etat.is_none_or(|a| t - a >= 5.0) {
            self.attente_etat = Some(t);
            self.ecrire(b"?");
        }
        // fichier fini et machine arrêtée depuis une demi-seconde : gSender rend la main
        if let Some(f) = self.fin_envoi {
            if self.actif() != "Idle" {
                self.fin_envoi = Some(t);
            } else if t - f > 0.5 {
                self.arreter(p);
            }
        }
    }
}
