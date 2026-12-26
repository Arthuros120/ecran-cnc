//! Ce que l'écran sait de la machine, et comment chaque message de gSender le change.
//! Aucun accès au réseau ici : les commandes à envoyer sont rendues à l'appelant.

use crate::calibrage::{Calibrage, Etape};
use crate::gcode::{self, Fichier};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const HORS_COURSE: &str = "Ça sort de la course de la machine. Décalez la pièce, puis refaites le zéro.";

pub type Reglages = BTreeMap<u32, String>;

/// L'état de la carte GRBL, sous les noms que GRBL lui donne.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Machine {
    /// La carte n'a encore rien dit.
    #[default]
    Inconnue,
    Idle,
    Run,
    Hold,
    Jog,
    Alarm,
    Door,
    Check,
    Home,
    Sleep,
    /// Un état que cet écran ne connaît pas : la machine est alors tenue pour occupée.
    Autre,
}
impl Machine {
    fn lire(nom: &str) -> Self {
        match nom {
            "" => Machine::Inconnue,
            "Idle" => Machine::Idle,
            "Run" => Machine::Run,
            "Hold" => Machine::Hold,
            "Jog" => Machine::Jog,
            "Alarm" => Machine::Alarm,
            "Door" => Machine::Door,
            "Check" => Machine::Check,
            "Home" => Machine::Home,
            "Sleep" => Machine::Sleep,
            _ => Machine::Autre,
        }
    }
    /// Rien ne bouge et rien n'est en attente : la veille et l'écran de démarrage sont permis.
    pub fn au_repos(self) -> bool {
        matches!(self, Machine::Inconnue | Machine::Idle | Machine::Sleep)
    }
}

/// Où en est l'envoi du fichier par gSender (« workflow »).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Flux {
    #[default]
    Idle,
    Running,
    Paused,
    /// Un état que cet écran ne connaît pas : compté comme un usinage en cours.
    Autre,
}
impl Flux {
    fn lire(nom: &str) -> Self {
        match nom {
            "idle" => Flux::Idle,
            "running" => Flux::Running,
            "paused" => Flux::Paused,
            _ => Flux::Autre,
        }
    }
}

#[derive(Clone, Default)]
pub struct Palpage {
    pub lance_ici: bool,
    pub prb: Option<f64>,
    pub vu: Option<Instant>,
}

#[derive(Clone, Default)]
pub struct Travail {
    pub nom: String,
    pub total: f64,
    pub recu: f64,
    pub debut: f64,
    pub fin: f64,
    pub ecoule: f64,
    pub restant: f64,
    pub estime: f64,
    pub pause_m6: bool,
    pub pause_fichier: bool,
    pub pause_erreur: Option<String>,
}

#[derive(Clone, Default)]
pub struct Etat {
    /// Ce que gSender voit de branché. Rien tant qu'il n'a pas répondu.
    pub peripheriques: Option<Vec<Peripherique>>,
    /// Le port que l'on a demandé à gSender d'ouvrir, tant qu'il n'a pas répondu.
    pub connexion: Option<String>,
    pub lien: bool,
    pub port: Option<String>,
    pub mach: Machine,
    pub sous: i64,
    pub alarme: Option<String>,
    pub mpos: [f64; 3],
    pub wpos: [f64; 3],
    pub wco: Option<[f64; 3]>,
    pub contact: bool,
    pub flux: Flux,
    pub job: Travail,
    pub course: Option<f64>,
    pub fichier: Option<String>,
    pub empreinte: u64,
    pub contenu: Arc<Fichier>,
    /// Nombre d'étapes de préparation déjà faites, de 0 à 6.
    pub fait: u8,
    pub home: bool,
    pub arret: bool,
    pub fini: Option<(String, f64)>,
    pub home_en_cours: Option<Instant>,
    pub palpage: Option<Palpage>,
    /// 0 : rien vu, 1 : contact fermé, 2 : contact fermé puis ouvert.
    pub essai_contact: u8,
    /// Un palpage réussi depuis le dernier Home, sans alarme depuis : le zéro Z peut être gardé si la fraise
    /// et l'épaisseur de la pièce n'ont pas changé. C'est à la personne de le dire.
    pub palpe: bool,
    pub stop_en_cours: bool,
    /// Un trajet lancé ici est en cours : « en haut », « au zéro » ou le contour.
    pub trajet: bool,
    pub contour: bool,
    pub calibrage: Option<Calibrage>,
    /// Capteurs de fin de course enfoncés, X, Y et Z.
    pub capteurs: [bool; 3],
    pub reglages: Option<Reglages>,
    /// Cale, vitesses, marge : ce qui dépend de la machine, lu dans `parametres.json`.
    pub mesures: crate::reglages::Mesures,
    pub avis: Option<(String, Instant)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Peripherique {
    pub port: String,
    /// gSender reconnaît une carte de CNC à sa puce USB.
    pub cnc: bool,
}
impl Peripherique {
    pub fn nom(&self) -> &str {
        self.port.rsplit('/').next().unwrap_or(&self.port)
    }
}

pub fn num(v: &Value) -> f64 {
    v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())).unwrap_or(0.0)
}
fn texte(v: &Value) -> Option<String> {
    match v {
        Value::Null | Value::Bool(false) => None,
        Value::String(s) if s.is_empty() => None,
        Value::String(s) => Some(s.clone()),
        v => Some(v.to_string()),
    }
}
fn vrai(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}
fn axes(v: &Value) -> Option<[f64; 3]> {
    v.is_object().then(|| [num(&v["x"]), num(&v["y"]), num(&v["z"])])
}
pub fn fr(n: f64, d: usize) -> String {
    let s = format!("{n:.d$}");
    let s = if s.trim_start_matches('-').chars().all(|c| c == '0' || c == '.') {
        s.trim_start_matches('-').to_string()
    } else {
        s
    };
    s.replace('.', ",").replace('-', "\u{2212}")
}

/// Un fichier G-code reçu de gSender, lu et prêt à entrer dans l'état.
#[derive(Default)]
pub struct Lecture {
    empreinte: u64,
    contenu: Arc<Fichier>,
    vide: bool,
}
impl Lecture {
    /// Lit le fichier porté par un message « file:load » ou « file:fetch » ; rien pour les autres messages.
    /// `connus` : des contenus déjà lus, avec leur empreinte, pour ne pas relire le même fichier.
    pub fn faire(nom: &str, a: &[Value], connus: &[(u64, Arc<Fichier>)]) -> Option<Lecture> {
        if !matches!(nom, "file:load" | "file:fetch") {
            return None;
        }
        let g = a.first()?.as_str()?;
        let empreinte = gcode::empreinte(g);
        let contenu = connus.iter().find(|c| c.0 == empreinte && c.1.id != 0).map(|c| c.1.clone());
        Some(Lecture { empreinte, contenu: contenu.unwrap_or_else(|| Arc::new(gcode::lire(g))), vide: g.is_empty() })
    }
}

/// Commandes à envoyer à gSender après un message : nom puis arguments.
pub type Commandes = Vec<Value>;

impl Etat {
    pub fn nouveau() -> Self {
        Etat::default()
    }

    pub fn dire(&mut self, t: impl Into<String>) {
        self.avis = Some((t.into(), Instant::now()));
    }

    /// Le fichier et l'avis restent : ils ne dépendent pas de la connexion de la CNC.
    pub fn oublier_machine(&mut self) {
        *self = Etat {
            lien: self.lien,
            fichier: self.fichier.take(),
            empreinte: self.empreinte,
            peripheriques: self.peripheriques.take(),
            connexion: self.connexion.take(),
            contenu: self.contenu.clone(),
            avis: self.avis.take(),
            mesures: self.mesures,
            ..Etat::nouveau()
        };
    }

    /// Reprendre la préparation à une étape déjà faite. Le Home (étape 0) ne se « reprend » pas : il se refait.
    pub fn revenir_etape(&mut self, etape: u8) {
        if (1..self.fait).contains(&etape) && self.libre() {
            self.fait = etape;
            self.essai_contact = 0;
        }
    }
    /// « C'est fait ». Le Home et le palpage ne se valident pas à la main : c'est la machine qui les prouve.
    pub fn etape_suivante(&mut self) {
        if self.fait == 5 && self.contact {
            return self.dire("La cale touche encore la fraise.");
        }
        if matches!(self.fait, 1 | 2 | 3 | 5) {
            self.fait += 1;
            self.essai_contact = 0;
        }
    }
    /// « Garder le palpage » : même fraise, même épaisseur. Seulement s'il y en a un de bon, Home fait, machine au repos.
    pub fn garder_palpage(&mut self) {
        if self.fait == 3 && self.palpe && self.home && self.libre() {
            self.fait = 6;
            self.essai_contact = 0;
        }
    }
    /// « Refaire le palpage » : la fraise ou la pièce a changé.
    pub fn refaire_palpage(&mut self) {
        self.palpe = false;
    }
    /// Après une pièce terminée : le Home reste bon, le reste de la préparation est à refaire.
    pub fn piece_suivante(&mut self) {
        self.fini = None;
        self.fait = if self.home { 1 } else { 0 };
    }

    pub fn libre(&self) -> bool {
        self.mach == Machine::Idle && self.flux == Flux::Idle && !self.trajet
    }
    /// Un déplacement que le bouton Stop peut arrêter.
    pub fn deplace(&self) -> bool {
        self.mach == Machine::Jog || self.trajet
    }
    pub fn usine(&self) -> bool {
        self.flux != Flux::Idle
    }

    fn charger(&mut self, lecture: Option<Lecture>, nom: Option<String>) {
        let nom = lecture.as_ref().filter(|l| !l.vide).and(nom.or(Some("Sans nom".into())));
        let Lecture { empreinte, contenu, .. } = lecture.unwrap_or_default();
        // un fichier refait sous le même nom compte aussi comme neuf
        let neuf = nom != self.fichier || empreinte != self.empreinte;
        self.empreinte = empreinte;
        self.contenu = contenu;
        self.fichier = nom;
        if neuf && !self.usine() {
            // autre fichier = autre fraise, on repalpe
            self.fini = None;
            self.fait = self.fait.min(3);
        }
    }

    pub fn evenement(&mut self, nom: &str, a: &[Value]) -> Commandes {
        let lecture = Lecture::faire(nom, a, &[]);
        self.evenement_lu(nom, a, lecture)
    }
    /// Comme `evenement`, avec le fichier déjà lu par `Lecture::faire` : lire un gros fichier prend du temps,
    /// et ne doit pas se faire pendant que l'état est verrouillé (l'écran et le bouton Stop l'attendraient).
    pub fn evenement_lu(&mut self, nom: &str, a: &[Value], lecture: Option<Lecture>) -> Commandes {
        let rien = Value::Null;
        let arg = |i: usize| a.get(i).unwrap_or(&rien);
        let mut envoyer = Vec::new();
        match nom {
            "serialport:list" => {
                let l = |i: usize, cnc| {
                    arg(i)
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(move |p| Some(Peripherique { port: p["port"].as_str()?.into(), cnc }))
                        .collect::<Vec<_>>()
                };
                self.peripheriques = Some([l(0, true), l(1, false)].concat());
            }
            "serialport:close" => self.oublier_machine(),
            "file:fetch" => self.charger(lecture, texte(&arg(1)["name"])),
            "file:load" if arg(3) != "SECONDARY" => self.charger(lecture, texte(arg(2))),
            "file:unload" => self.charger(None, None),
            "controller:settings" => {
                let s = &arg(1)["settings"];
                let c = num(&s["$132"]);
                if c > 0.0 {
                    // $132 arrive en dernier : la liste est complète
                    self.course = Some(c);
                    self.reglages = s.as_object().map(|o| {
                        o.iter().filter_map(|(k, v)| Some((k.strip_prefix('$')?.parse().ok()?, texte(v)?))).collect()
                    });
                }
            }
            "controller:state" => self.machine(&arg(1)["status"]),
            "homing:has-homed" => {
                if vrai(arg(0))
                    && self.home_en_cours.is_none()
                    && self.mach != Machine::Alarm
                    && !self.home
                    && !self.arret
                {
                    self.home = true;
                    self.fait = self.fait.max(1);
                }
            }
            "serialport:read" => {
                let l = arg(0).as_str().unwrap_or("").trim();
                if l == "ok"
                    && self.mach != Machine::Alarm
                    && self.home_en_cours.is_some_and(|t| t.elapsed() > Duration::from_millis(700))
                {
                    self.home_en_cours = None;
                    self.home = true;
                    self.arret = false;
                    self.fait = self.fait.max(1);
                    // pendant le Home la carte ignore les demandes d'état ; gSender attendrait 5 s
                    envoyer.push(json!(["statusreport"]));
                }
                if let Some(z) = l
                    .strip_prefix("[PRB:")
                    .and_then(|p| p.strip_suffix(":1]"))
                    .and_then(|p| p.split(',').nth(2)?.parse().ok())
                {
                    // palpage réussi, lancé d'ici ou depuis gSender
                    let p = self.palpage.get_or_insert_with(Default::default);
                    p.prb = Some(z);
                    p.vu = Some(Instant::now());
                }
            }
            "sender:status" => {
                let j = arg(0);
                let r = &j["holdReason"];
                self.job = Travail {
                    nom: texte(&j["name"]).unwrap_or_default(),
                    total: num(&j["total"]),
                    recu: num(&j["received"]),
                    debut: num(&j["startTime"]),
                    fin: num(&j["finishTime"]),
                    ecoule: num(&j["timeRunning"]),
                    restant: num(&j["remainingTime"]),
                    estime: num(&j["estimatedTime"]),
                    pause_m6: r["data"] == "M6",
                    pause_fichier: vrai(&r["data"]),
                    pause_erreur: texte(&r["err"]),
                };
            }
            "workflow:state" => self.travail(Flux::lire(arg(0).as_str().unwrap_or("idle"))),
            "error" => {
                let e = arg(0);
                let vraie_alarme = e["type"] == "ALARM" && texte(&e["code"]).is_some_and(|c| c.parse::<u32>().is_ok());
                if self.home_en_cours.is_some() && (vraie_alarme || (e.is_object() && e["type"] != "ALARM")) {
                    // Home interrompu ou refusé : la machine reste à considérer en alarme
                    self.home_en_cours = None;
                    self.home = false;
                    self.mach = Machine::Alarm;
                    self.alarme = texte(&e["code"]).filter(|_| vraie_alarme).or(Some("?".into()));
                }
                if e.is_object() && e["type"] != "ALARM" {
                    let code = texte(&e["code"]).unwrap_or_default();
                    if code == "15" && self.trajet {
                        self.trajet = false;
                        self.dire(HORS_COURSE);
                    } else if code == "15" {
                        self.dire("En bout de course : allez dans l’autre sens.");
                    } else {
                        self.dire(format!("Refusé par la CNC (erreur {code})."));
                    }
                    if self.palpage.as_ref().is_some_and(|p| p.prb.is_none()) {
                        self.palpage = None;
                        self.essai_contact = 0;
                    }
                }
            }
            _ => {}
        }
        envoyer
    }

    fn machine(&mut self, st: &Value) {
        let nouveau = Machine::lire(st["activeState"].as_str().unwrap_or(""));
        // Home lancé depuis une alarme : gSender répète parfois l'ancien état juste après le départ.
        // Une vraie alarme passe d'abord par « error », qui efface `home_en_cours`.
        let perime =
            nouveau == Machine::Alarm && self.home_en_cours.is_some_and(|t| t.elapsed() < Duration::from_secs(2));
        let nouveau = if perime { Machine::Home } else { nouveau };
        let avant = std::mem::replace(&mut self.mach, nouveau);
        self.sous = num(&st["subState"]) as i64;
        self.mpos = axes(&st["mpos"]).unwrap_or(self.mpos);
        self.wpos = axes(&st["wpos"]).unwrap_or(self.wpos);
        self.wco = axes(&st["wco"]).or(self.wco);
        self.contact = vrai(&st["probeActive"]) || vrai(&st["pinState"]["P"]);
        self.capteurs = ["X", "Y", "Z"].map(|a| vrai(&st["pinState"][a]));
        if let Some(c) = self.calibrage.as_mut().filter(|c| c.etape == Etape::Essai) {
            let p = self.capteurs[c.axe];
            if matches!((c.capteur, p), (0, false) | (1, true) | (2, false)) {
                c.capteur += 1;
            }
        }
        if self.mach == Machine::Home && avant != Machine::Home {
            self.home_en_cours = Some(Instant::now());
            self.home = false;
            self.palpe = false;
            self.fait = 0;
            self.arret = false;
            self.fini = None;
        }
        if self.mach == Machine::Alarm {
            self.alarme = texte(&st["alarmCode"]).or(Some("?".into()));
            self.home = false;
            self.palpe = false;
            self.fait = 0;
            self.home_en_cours = None;
            self.palpage = None;
            self.fini = None;
        } else {
            self.alarme = None;
        }
        // essai du contact avant palpage : il faut l'avoir vu se fermer, puis s'ouvrir
        if self.fait == 4 && self.palpage.is_none() {
            match (self.contact, self.essai_contact) {
                (true, 0) => self.essai_contact = 1,
                (false, 1) => self.essai_contact = 2,
                _ => {}
            }
        }
        self.verifier_palpage();
    }

    /// Le zéro Z posé doit correspondre à la cale de 1,6 mm.
    pub fn verifier_palpage(&mut self) {
        let Some(Palpage { prb: Some(prb), vu: Some(vu), .. }) = self.palpage else { return };
        let (true, Some(wco)) = (self.mach == Machine::Idle, self.wco) else { return };
        let cale = prb - wco[2];
        let voulue = self.mesures.cale;
        if (cale - voulue).abs() < 0.15 && vu.elapsed() > Duration::from_millis(600) {
            self.palpage = None;
            self.essai_contact = 0;
            if self.home {
                self.palpe = true;
                self.fait = self.fait.max(5);
            }
        } else if vu.elapsed() > Duration::from_secs(5) {
            self.palpage = None;
            self.essai_contact = 0;
            self.fait = self.fait.min(4);
            self.dire(format!(
                "Zéro Z faux : cale comptée à {} mm au lieu de {}. Palpez depuis cet écran.",
                fr(cale, 1),
                fr(voulue, 1)
            ));
        }
    }

    fn travail(&mut self, w: Flux) {
        if self.usine() && w == Flux::Idle {
            let j = &self.job;
            self.stop_en_cours = false;
            if j.fin > 0.0 && j.total > 0.0 && j.recu >= j.total {
                self.fini = Some((j.nom.clone(), j.fin - j.debut));
            } else {
                // Arrêté au repos, la carte garde sa position : le Home, la pièce et le zéro restent bons.
                // (Arrêtée en plein mouvement, elle passe en alarme, et l'alarme efface tout.)
                self.arret = true;
                self.fait = if self.home { self.fait.min(3) } else { 0 };
            }
        }
        if w == Flux::Running {
            self.fini = None;
            self.arret = false;
            self.palpage = None;
            // gSender passe avant tout : une mesure en attente est abandonnée
            self.calibrage = None;
        }
        self.flux = w;
    }

    /// Course encore disponible sous le zéro pièce, en mm.
    fn reserve(&self) -> Option<f64> {
        let z = self.wco?[2];
        let r = self.course? + z;
        (z <= 0.0 && r >= 0.0).then_some(r)
    }
    /// Texte à afficher, et vrai si le fichier descend trop bas.
    pub fn profondeur(&self) -> (String, bool) {
        let court = |n: f64| fr(n, 1).trim_end_matches(",0").to_string();
        let Some(zmin) = self.contenu.zmin.filter(|_| self.fichier.is_some()) else {
            return ("Inconnue".into(), false);
        };
        let besoin = (-zmin).max(0.0);
        match self.reserve() {
            None => (format!("Il faut {} mm, à vérifier", court(besoin)), false),
            Some(r) if besoin > r => {
                (format!("Trop profond : il faut {} mm, il en reste {}", court(besoin), court(r)), true)
            }
            Some(r) => (format!("Il faut {} mm, il en reste {} : c’est bon", court(besoin), court(r)), false),
        }
    }
    /// Le contour demande un fichier et le zéro X et Y de la pièce.
    pub fn peut_contour(&self) -> bool {
        self.libre() && self.home && self.fait >= 3 && self.fichier.is_some() && self.contenu.contour.len() > 1
    }
    /// Vrai si un point, compté depuis le zéro pièce, dépasse la course X ou Y réglée dans la carte.
    pub fn hors_course(&self, points: &[[f64; 2]]) -> bool {
        let (Some(wco), Some(r)) = (self.wco, &self.reglages) else { return false };
        let max =
            [130, 131].map(|k| r.get(&k).and_then(|v| v.parse::<f64>().ok()).filter(|v| *v > 0.0).unwrap_or(f64::MAX));
        points.iter().any(|p| (0..2).any(|i| (p[i] + wco[i]).abs() > max[i]))
    }
    /// Vrai si la zone usinée par le fichier, posée au zéro pièce, sort de la course X ou Y.
    /// Sans zéro pièce ou sans réglages lus dans la carte, rien n'est refusé : la carte garde ses propres limites.
    pub fn trop_large(&self) -> bool {
        self.fichier.is_some()
            && self.hors_course(&self.contenu.contour.iter().map(|p| p.map(f64::from)).collect::<Vec<_>>())
    }
    pub fn empechement(&self) -> Option<&'static str> {
        if self.fichier.is_none() {
            Some("Aucun fichier")
        } else if self.fait < 6 || !self.home {
            Some("Préparation à finir")
        } else if self.profondeur().1 {
            Some("Fichier trop profond")
        } else if self.trop_large() {
            Some("Fichier trop large")
        } else if !self.libre() {
            Some("La machine bouge")
        } else {
            None
        }
    }
    pub fn pourcent(&self) -> u32 {
        if self.job.total <= 0.0 {
            return 0;
        }
        ((100.0 * self.job.recu / self.job.total) as u32).min(if self.usine() { 99 } else { 100 })
    }
    pub fn reste(&self) -> String {
        let (j, p) = (&self.job, self.pourcent() as f64);
        let mut s = j.restant;
        if s <= 0.0 && p >= 5.0 {
            s = j.ecoule / 1000.0 * (100.0 - p) / p;
        }
        match s {
            s if s <= 0.0 => "…".into(),
            s if s < 60.0 => "< 1 min".into(),
            s if s < 5940.0 => format!("{} min", (s / 60.0).round()),
            s => {
                let m = (s / 60.0).round() as u64;
                format!("{} h {:02}", m / 60, m % 60)
            }
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    fn etat(e: &mut Etat, mach: &str, z: f64, wz: f64) {
        e.evenement("controller:state", &[json!("Grbl"), json!({"status":{"activeState":mach,"mpos":{"x":"1","y":"2","z":z},"wpos":{"x":0,"y":0,"z":0},"wco":{"x":0,"y":0,"z":wz},"alarmCode":2}})]);
    }
    fn pret() -> Etat {
        let mut e = Etat::nouveau();
        (e.lien, e.port) = (true, Some("p".into()));
        e.evenement("controller:settings", &[json!("Grbl"), json!({"settings":{"$22":"1","$132":"72.000"}})]);
        etat(&mut e, "Idle", 0.0, -60.0);
        e.evenement("homing:has-homed", &[json!(true)]);
        e.evenement("file:load", &[json!("G90\nG0 X0 Y0 Z5\nG1 Z-2.5"), json!(3), json!("a.nc")]);
        e.fait = 6;
        e
    }
    #[test]
    fn demarrage() {
        let mut e = pret();
        assert_eq!(e.empechement(), None);
        e.evenement("file:load", &[json!("G90\nG0 Z5\nG1 Z-20"), json!(3), json!("b.nc")]);
        assert_eq!(e.fait, 3);
        e.fait = 6;
        assert_eq!(e.empechement(), Some("Fichier trop profond"));
        etat(&mut e, "Alarm", 0.0, -60.0);
        assert!(!e.home && e.fait == 0 && e.alarme.as_deref() == Some("2"));
        assert_eq!(e.empechement(), Some("Préparation à finir"));
    }
    #[test]
    fn fin_et_arret() {
        let mut e = pret();
        e.evenement("workflow:state", &[json!("running")]);
        e.evenement("sender:status", &[json!({"name":"a.nc","total":10,"received":4,"finishTime":0})]);
        assert_eq!(e.pourcent(), 40);
        e.evenement("workflow:state", &[json!("idle")]);
        // arrêté au repos : le Home, la pièce et le zéro restent bons ; la fraise et le palpage sont redemandés
        assert!(e.arret && e.home && e.fait == 3 && e.fini.is_none());
    }
    #[test]
    fn palpage_garde_ou_refait() {
        // sans palpage réussi, rien à garder
        let mut e = pret();
        e.fait = 3;
        e.garder_palpage();
        assert_eq!(e.fait, 3);
        // avec : la préparation est finie d'un coup, seulement à l'étape de la fraise et machine au repos
        e.palpe = true;
        etat(&mut e, "Jog", 0.0, -60.0);
        e.garder_palpage();
        assert_eq!(e.fait, 3);
        etat(&mut e, "Idle", 0.0, -60.0);
        e.garder_palpage();
        assert_eq!(e.fait, 6);
        // un autre fichier : la question est reposée, le palpage n'est pas perdu
        e.evenement("file:load", &[json!("G90\nG0 Z5\nG1 Z-1"), json!(3), json!("c.nc")]);
        assert!(e.fait == 3 && e.palpe);
        // « Refaire » l'oublie
        e.refaire_palpage();
        e.garder_palpage();
        assert!(e.fait == 3 && !e.palpe);
        // une alarme ou un nouveau Home l'effacent
        e.palpe = true;
        etat(&mut e, "Alarm", 0.0, -60.0);
        assert!(!e.palpe);
        e.palpe = true;
        etat(&mut e, "Home", 0.0, -60.0);
        assert!(!e.palpe);
        let mut e = pret();
        e.evenement("workflow:state", &[json!("running")]);
        e.evenement(
            "sender:status",
            &[json!({"name":"a.nc","total":10,"received":10,"startTime":1000,"finishTime":61000})],
        );
        e.evenement("workflow:state", &[json!("idle")]);
        assert_eq!(e.fini, Some(("a.nc".into(), 60000.0)));
        assert!(e.home);
    }
    #[test]
    fn contact_avant_palpage() {
        let mut e = pret();
        e.fait = 4;
        let c = |e: &mut Etat, p: bool| {
            e.evenement("controller:state", &[json!("Grbl"), json!({"status":{"activeState":"Idle","probeActive":p}})])
        };
        c(&mut e, false);
        assert_eq!(e.essai_contact, 0);
        c(&mut e, true);
        c(&mut e, false);
        assert_eq!(e.essai_contact, 2);
        e.evenement("serialport:read", &[json!("[PRB:0.000,0.000,-57.500:1]")]);
        assert_eq!(e.palpage.unwrap().prb, Some(-57.5));
    }
    #[test]
    fn etapes_a_la_main() {
        let mut e = pret();
        // ni le Home ni le palpage ne se valident à la main
        for (avant, apres) in [(0, 0), (1, 2), (2, 3), (3, 4), (4, 4), (5, 6), (6, 6)] {
            e.fait = avant;
            e.etape_suivante();
            assert_eq!(e.fait, apres);
        }
        e.fait = 5;
        e.contact = true;
        e.etape_suivante();
        assert!(e.fait == 5 && e.avis.is_some());
        // on ne revient que sur une étape déjà faite, jamais sur le Home, jamais machine occupée
        e.fait = 4;
        for (vers, apres) in [(0, 4), (4, 4), (5, 4), (2, 2)] {
            e.revenir_etape(vers);
            assert_eq!(e.fait, apres);
            e.fait = 4;
        }
        e.trajet = true;
        e.revenir_etape(2);
        assert_eq!(e.fait, 4);
        let mut e = pret();
        e.fini = Some(("a.nc".into(), 1.0));
        e.piece_suivante();
        assert!(e.fini.is_none() && e.fait == 1);
    }
    #[test]
    fn peripheriques() {
        let mut e = Etat::nouveau();
        e.evenement(
            "serialport:list",
            &[
                json!([{"port":"/dev/ttyUSB0","manufacturer":"1a86","inuse":false}]),
                json!([{"port":"/dev/ttyAMA0"}, {}]),
                json!([]),
            ],
        );
        let l = e.peripheriques.clone().unwrap();
        assert_eq!(l.iter().map(|p| (p.nom(), p.cnc)).collect::<Vec<_>>(), [("ttyUSB0", true), ("ttyAMA0", false)]);
        e.oublier_machine();
        assert_eq!(e.peripheriques, Some(l));
    }
    #[test]
    fn contour_et_course() {
        let mut e = pret();
        e.evenement("file:load", &[json!("G90 G0 X0 Y0 Z5\nG1 Z-1\nG1 X40\nG1 Y30"), json!(3), json!("c.nc")]);
        assert!(e.peut_contour());
        e.fait = 2;
        assert!(!e.peut_contour());
        e.reglages = Some([(130, "295".into()), (131, "166".into())].into());
        e.wco = Some([10.0, -105.0, -60.0]);
        assert!(
            !e.hors_course(&[[0.0, -61.0]])
                && e.hors_course(&[[0.0, 0.0], [0.0, -64.0]])
                && e.hors_course(&[[290.0, 0.0]])
        );
        e.trajet = true;
        e.evenement("error", &[json!({"type": "ERROR", "code": 15})]);
        assert!(!e.trajet);
    }
    #[test]
    fn fichier_deja_lu() {
        let mut e = pret();
        let (texte, avant) = ("G90\nG0 X0 Y0 Z5\nG1 Z-2.5", e.contenu.clone());
        // le même texte, déjà lu : pas de seconde lecture
        let l = Lecture::faire("file:load", &[json!(texte)], &[(e.empreinte, avant.clone())]);
        e.evenement_lu("file:load", &[json!(texte), json!(3), json!("a.nc")], l);
        assert!(Arc::ptr_eq(&e.contenu, &avant) && e.fait == 6);
        // un autre texte : lu, et la préparation recule
        e.evenement("file:load", &[json!("G90\nG0 X0 Y0 Z5\nG1 Z-1"), json!(3), json!("a.nc")]);
        assert!(!Arc::ptr_eq(&e.contenu, &avant) && e.contenu.zmin == Some(-1.0) && e.fait == 3);
        assert!(Lecture::faire("controller:state", &[json!("G0 X1")], &[]).is_none());
        // fichier vide ou retiré : plus de fichier
        e.evenement("file:load", &[json!(""), json!(0), json!("vide.nc")]);
        assert!(e.fichier.is_none());
        e.evenement("file:load", &[json!("G0 X1 Y1 Z1"), json!(1), json!("b.nc")]);
        e.evenement("file:unload", &[]);
        assert!(e.fichier.is_none() && e.contenu.trajet.is_empty());
    }
    #[test]
    fn etats_inconnus() {
        let mut e = pret();
        // un état de carte inconnu : ni libre, ni au repos
        etat(&mut e, "Tool", 0.0, -60.0);
        assert!(e.mach == Machine::Autre && !e.libre() && !e.mach.au_repos());
        etat(&mut e, "Idle", 0.0, -60.0);
        assert!(e.libre());
        // un état d'envoi inconnu compte comme un usinage : Démarrer reste bloqué
        e.evenement("workflow:state", &[json!("mystère")]);
        assert!(e.usine() && !e.libre());
        assert!(
            Etat::default().mach == Machine::Inconnue && Etat::default().mach.au_repos() && !Etat::default().usine()
        );
    }
    #[test]
    fn nombres() {
        assert_eq!(fr(-0.04, 1), "0,0");
        assert_eq!(fr(-1.25, 2), "\u{2212}1,25");
    }

    /// Séquence relevée sur gSender : un vieil état « Alarm » arrive juste après le départ du Home.
    #[test]
    fn home_depuis_une_alarme() {
        let etat = |e: &mut Etat, st: &str, code: Value| {
            e.evenement("controller:state", &[json!("Grbl"), json!({"status": {"activeState": st, "alarmCode": code}})])
        };
        let depart = |e: &mut Etat| {
            etat(e, "Alarm", json!(1));
            etat(e, "Home", json!(1));
            e.evenement("error", &[json!({"type": "ALARM", "code": "Homing"})]);
            etat(e, "Alarm", json!("Homing"));
            assert!(e.mach == Machine::Home && e.alarme.is_none() && !e.home);
            e.home_en_cours = Instant::now().checked_sub(Duration::from_secs(1));
        };
        let mut e = Etat::default();
        depart(&mut e);
        e.evenement("serialport:read", &[json!("ok")]);
        assert!(e.home && e.fait == 1);
        // une vraie alarme pendant le Home l'annule
        let mut e = Etat::default();
        depart(&mut e);
        e.evenement("error", &[json!({"type": "ALARM", "code": 9})]);
        etat(&mut e, "Alarm", json!(9));
        e.evenement("serialport:read", &[json!("ok")]);
        assert!(!e.home && e.alarme.as_deref() == Some("9"));
        // un Home refusé ne laisse pas l'écran sur « Home en cours »
        let mut e = Etat::default();
        depart(&mut e);
        e.evenement("error", &[json!({"type": "ERROR", "code": 5})]);
        assert!(!e.home && e.home_en_cours.is_none() && e.alarme.is_some());
    }
}
