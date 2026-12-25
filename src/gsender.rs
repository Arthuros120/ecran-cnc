//! Liaison avec gSender : client socket.io minimal, comme un écran de plus.
//! Il ne ferme jamais le port de la CNC et ne change aucun réglage.
//! Il demande à gSender de l'ouvrir seulement quand on touche la CNC dans la liste, et qu'aucune n'est connectée.
//! Il charge un fichier seulement quand on le choisit à l'écran, machine au repos, et ne le démarre jamais avec.

use crate::etat::{Etat, Palpage, CALE, DESCENTE, HORS_COURSE};
use crate::fichiers::Apercu;
use serde_json::{json, Value};
use std::net::{IpAddr, TcpStream, UdpSocket};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};
use tungstenite::protocol::{Role, WebSocketConfig};
use tungstenite::{client::client_with_config, Message, WebSocket};

#[derive(Clone)]
pub struct Liaison {
    etat: Arc<Mutex<Etat>>,
    adresse: Arc<Mutex<Option<String>>>,
    vers: Sender<String>,
    reveil: eframe::egui::Context,
}

const PORT: u16 = 8000;
/// La vitesse des cartes GRBL, et celle de gSender par défaut.
const VITESSE: u32 = 115200;

/// L'adresse de ce Pi sur le réseau : gSender n'écoute que sur elle. Aucun paquet n'est envoyé.
pub fn ip_locale() -> Option<IpAddr> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    s.local_addr().ok().map(|a| a.ip()).filter(|i| !i.is_unspecified())
}

impl Liaison {
    pub fn ouvrir(fixe: Option<String>, reveil: eframe::egui::Context) -> Self {
        let (vers, file) = channel();
        let l = Liaison { etat: Arc::new(Mutex::new(Etat::nouveau())), adresse: Default::default(), vers, reveil };
        let sortie: Arc<Mutex<Option<WebSocket<TcpStream>>>> = Default::default();
        let (a, s) = (l.clone(), sortie.clone());
        thread::spawn(move || a.boucle(fixe, s));
        thread::spawn(move || ecrire(file, sortie));
        let b = l.clone();
        thread::spawn(move || loop {
            b.chercher_cnc();
            b.reprendre_calibrage();
            thread::sleep(Duration::from_secs(2));
        });
        let c = l.clone();
        thread::spawn(move || loop {
            thread::sleep(Duration::from_millis(300));
            let mut e = c.etat();
            if e.palpage.is_some() {
                e.verifier_palpage();
                drop(e);
                c.reveil.request_repaint();
            }
        });
        l
    }

    /// Une fausse CNC, pour essayer l'écran sans machine.
    pub fn demo(reveil: eframe::egui::Context) -> Self {
        let (vers, file) = channel();
        let l = Liaison { etat: Arc::new(Mutex::new(Etat::nouveau())), adresse: Default::default(), vers, reveil };
        let d = l.clone();
        thread::spawn(move || crate::demo::tourner(d.etat, file, d.reveil));
        l
    }

    pub fn etat(&self) -> MutexGuard<'_, Etat> {
        self.etat.lock().unwrap_or_else(|p| p.into_inner())
    }
    /// « hôte:port » de gSender, s'il a répondu au moins une fois.
    pub fn adresse(&self) -> Option<String> {
        self.adresse.lock().unwrap().clone()
    }

    fn emettre(&self, v: Value) {
        let _ = self.vers.send(format!("42{v}"));
    }
    pub(crate) fn cmd(&self, args: Value) {
        let port = match &*self.etat() {
            Etat { lien: true, port: Some(p), .. } => p.clone(),
            _ => return,
        };
        let mut v = vec![json!("command"), json!(port)];
        v.extend(args.as_array().cloned().unwrap_or_default());
        self.emettre(Value::Array(v));
    }

    fn boucle(&self, fixe: Option<String>, sortie: Arc<Mutex<Option<WebSocket<TcpStream>>>>) {
        loop {
            let essais: Vec<String> = match &fixe {
                Some(a) => vec![a.clone()],
                None => ip_locale().map(|i| i.to_string()).into_iter().chain(["127.0.0.1".into()]).map(|h| format!("{h}:{PORT}")).collect(),
            };
            for a in essais {
                if let Some(ws) = connecter(&a) {
                    *self.adresse.lock().unwrap() = Some(a);
                    self.ecouter(ws, &sortie);
                    *sortie.lock().unwrap() = None;
                    let mut e = self.etat();
                    e.lien = false;
                    (e.connexion, e.peripheriques) = (None, None);
                    e.oublier_machine();
                    drop(e);
                    self.reveil.request_repaint();
                }
            }
            thread::sleep(Duration::from_secs(2));
        }
    }

    fn ecouter(&self, mut ws: WebSocket<TcpStream>, sortie: &Mutex<Option<WebSocket<TcpStream>>>) {
        let Ok(copie) = ws.get_ref().try_clone() else { return };
        *sortie.lock().unwrap() = Some(WebSocket::from_raw_socket(copie, Role::Client, None));
        // gSender envoie un signe de vie toutes les 25 s ; sans rien pendant 60 s, la liaison est morte.
        let _ = ws.get_ref().set_read_timeout(Some(Duration::from_secs(60)));
        while let Ok(m) = ws.read() {
            let Message::Text(t) = m else { continue };
            let t = t.as_str();
            if t == "2" {
                let _ = self.vers.send("3".into());
            } else if t.starts_with('0') {
                let _ = self.vers.send("40".into());
            } else if t.starts_with("40") {
                let mut e = self.etat();
                e.lien = true;
                e.oublier_machine();
                drop(e);
                self.chercher_cnc();
            } else if t.starts_with("41") {
                break;
            } else if let Some(r) = t.strip_prefix("431") {
                self.connexion_finie(r);
            } else if let Some(Ok(Value::Array(v))) = t.strip_prefix("42").map(serde_json::from_str) {
                let Some(nom) = v.first().and_then(Value::as_str) else { continue };
                let commandes = self.etat().evenement(nom, &v[1..]);
                for c in commandes {
                    self.cmd(c);
                }
            }
            // gSender envoie beaucoup de messages : une image tous les 60 ms suffit
            self.reveil.request_repaint_after(Duration::from_millis(60));
        }
    }

    fn chercher_cnc(&self) {
        let (true, Some(a)) = (self.etat().lien, self.adresse()) else { return };
        let Some(l) = lire_json(&format!("http://{a}/api/controllers")) else { return };
        let port = l.as_array().and_then(|l| l.iter().find_map(|c| c["port"].as_str().filter(|p| !p.is_empty())));
        let mut e = self.etat();
        if e.port.as_deref() == port || !e.lien {
            return;
        }
        e.oublier_machine();
        e.port = port.map(Into::into);
        if port.is_some() {
            e.connexion = None;
        }
        drop(e);
        if let Some(p) = port {
            // rejoint la connexion déjà ouverte, sans rien relancer
            self.emettre(json!(["addclient", p]));
            self.emettre(json!(["file:fetch"]));
        }
        self.reveil.request_repaint();
    }

    pub(crate) fn attendre(&self, ms: u64, mut cond: impl FnMut(&Etat) -> bool) -> bool {
        let fin = Instant::now() + Duration::from_millis(ms);
        loop {
            if cond(&self.etat()) {
                return true;
            }
            if Instant::now() > fin {
                return false;
            }
            thread::sleep(Duration::from_millis(50));
        }
    }
    pub(crate) fn a_part(&self, f: impl FnOnce(Liaison) + Send + 'static) {
        let l = self.clone();
        thread::spawn(move || {
            f(l.clone());
            l.reveil.request_repaint();
        });
    }
    fn verifier(&self, cond: impl Fn(&Etat) -> bool + Send + 'static) {
        self.a_part(move |l| {
            if !l.attendre(2500, cond) {
                l.etat().dire("La CNC n’a pas répondu. Regardez gSender.");
            }
        });
    }

    // ---------- les boutons ----------

    /// Demande à gSender ce qui est branché ; la réponse arrive par « serialport:list ».
    pub fn lister(&self) {
        self.emettre(json!(["list"]));
    }
    /// Comme le bouton Connect de gSender. Ne fait bouger aucun axe.
    pub fn connecter_cnc(&self, port: &str) {
        let mut e = self.etat();
        if !e.lien || e.port.is_some() || e.connexion.is_some() {
            return;
        }
        e.connexion = Some(port.into());
        drop(e);
        let v = json!(["open", port, {"baudrate": VITESSE, "network": false, "defaultFirmware": "Grbl"}]);
        // le 1 demande une réponse à gSender : « 431[erreur] »
        let _ = self.vers.send(format!("421{v}"));
        self.a_part(|l| {
            // gSender abandonne de lui-même au bout de 10 s
            if !l.attendre(14_000, |e| e.connexion.is_none()) {
                l.connexion_finie("[{}]");
            }
        });
    }
    fn connexion_finie(&self, reponse: &str) {
        let ok = serde_json::from_str::<Value>(reponse).is_ok_and(|v| v[0].is_null());
        if ok {
            self.chercher_cnc();
        }
        self.etat().connexion = None;
        self.a_part(move |l| {
            // gSender accepte aussi une carte muette : la CNC peut être éteinte et son USB alimenté par le Pi
            let vivante = ok && l.attendre(6000, |e| !e.mach.is_empty());
            l.etat().dire(match (ok, vivante) {
                (true, true) => "CNC connectée. Dans gSender, touchez aussi « Connect to CNC ».",
                (true, false) => "La CNC ne répond pas. Vérifiez qu’elle est allumée.",
                _ => "Connexion impossible. Vérifiez que la CNC est allumée.",
            });
        });
        self.reveil.request_repaint();
    }

    pub fn home(&self) {
        self.a_part(|l| {
            let bloquee = matches!(&*l.etat(), Etat { alarme: Some(a), .. } if a != "Homing");
            if bloquee {
                l.cmd(json!(["reset"]));
                thread::sleep(Duration::from_millis(1200));
            }
            // Un capteur enfoncé loin du Home tromperait la CNC : elle croirait y être et pousserait plus loin.
            let coince = { let e = l.etat(); (0..3).any(|i| e.capteurs[i] && e.mpos[i].abs() > 20.0) };
            if coince {
                return l.etat().dire("Un capteur est enfoncé à l’opposé du Home. Écartez l’axe à la main, puis recommencez.");
            }
            l.cmd(json!(["homing"]));
            l.verifier(|e| e.home_en_cours.is_some() || e.home || e.mach == "Alarm");
        });
    }
    /// Un déplacement relatif. En diagonale, X et Y partent ensemble, en ligne droite.
    pub fn jog(&self, d: [f64; 3]) {
        let mut e = self.etat();
        if e.usine() || e.trajet || !["Idle", "Jog"].contains(&e.mach.as_str()) {
            return e.dire("La machine est occupée.");
        }
        drop(e);
        self.cmd(json!(["gcode", ligne_jog(d)]));
    }
    pub fn jog_stop(&self) {
        let trajet = std::mem::take(&mut self.etat().trajet);
        self.cmd(json!(["jog:cancel"]));
        if trajet {
            // appuyé pile entre deux lignes du contour, le premier ordre peut arriver trop tôt
            self.a_part(|l| {
                for _ in 0..3 {
                    thread::sleep(Duration::from_millis(200));
                    if l.etat().mach == "Jog" {
                        l.cmd(json!(["jog:cancel"]));
                    }
                }
            });
        }
    }
    pub fn zero_xy(&self) {
        if self.etat().libre() {
            self.cmd(json!(["gcode", "G10 L20 P0 X0 Y0"]));
            let mut e = self.etat();
            e.fait = e.fait.max(3);
        }
    }
    pub fn palper(&self) {
        let mut e = self.etat();
        if !e.libre() || e.contact || e.essai_contact < 2 {
            return;
        }
        let z = e.mpos[2];
        let d = match e.course {
            Some(c) if z <= 0.0 => DESCENTE.min(c + z - 0.5),
            _ => DESCENTE,
        };
        if d < 2.0 {
            return e.dire("La fraise est déjà trop bas : pas assez de course pour palper.");
        }
        e.palpage = Some(Palpage { lance_ici: true, ..Default::default() });
        drop(e);
        self.cmd(json!(["gcode", ["G21 G91", format!("G38.2 Z-{d:.2} F100"), "G0 Z2", "G38.2 Z-3 F40", "G4 P0.15", format!("G10 L20 P0 Z{CALE}"), "G0 Z10", "G90"]]));
    }
    /// Monte la fraise tout en haut.
    pub fn fraise_en_haut(&self) {
        self.trajet(vec![], false);
    }
    /// Monte d'abord, puis va au-dessus du zéro X et Y de la pièce, sans redescendre.
    pub fn aller_au_zero(&self) {
        self.trajet(vec![[0.0; 2]], false);
    }
    /// Fait le tour de la zone à usiner, fraise tout en haut : elle ne peut toucher ni la pièce ni les brides.
    pub fn faire_contour(&self) {
        let mut e = self.etat();
        if !e.peut_contour() {
            return;
        }
        let mut p: Vec<[f64; 2]> = e.contenu.contour.iter().map(|p| p.map(|v| (v as f64 * 1000.0).round() / 1000.0)).collect();
        if e.hors_course(&p) {
            return e.dire(HORS_COURSE);
        }
        // on part du coin le plus proche, et on y revient
        let ecart = |q: &[f64; 2]| (q[0] - e.wpos[0]).hypot(q[1] - e.wpos[1]);
        let i = (0..p.len()).min_by(|&a, &b| ecart(&p[a]).total_cmp(&ecart(&p[b]))).unwrap_or(0);
        p.rotate_left(i);
        p.push(p[0]);
        drop(e);
        self.cmd(json!(["gcode", "M5"]));
        self.trajet(p, true);
    }
    /// En déplacements « jog » : Stop les arrête net, sans alarme ni position perdue.
    /// X et Y ne partent que si la fraise est vraiment arrivée en haut.
    /// Les lignes partent une par une : gSender enverrait la suite d'une liste même après Stop.
    fn trajet(&self, points: Vec<[f64; 2]>, contour: bool) {
        let mut e = self.etat();
        if !e.libre() || !e.home {
            return;
        }
        (e.trajet, e.contour) = (true, contour);
        drop(e);
        self.a_part(move |l| {
            l.cmd(json!(["gcode", "$J=G21G90G53Z-1F1000"]));
            // l'axe Z peut mettre 45 s à remonter toute sa course
            let haut = l.arrivee(90_000, |e| e.mach == "Idle" && e.mpos[2] > -1.2);
            if !l.etat().trajet {
                return;
            }
            if !haut {
                let mut e = l.etat();
                e.trajet = false;
                return e.dire("La fraise n’est pas arrivée en haut. X et Y n’ont pas bougé.");
            }
            for (i, [x, y]) in points.iter().copied().enumerate() {
                if !l.etat().trajet {
                    return;
                }
                l.cmd(json!(["gcode", format!("$J=G21G90X{x}Y{y}F1500")]));
                let fin = i + 1 == points.len();
                let ok = l.arrivee(60_000, |e| (e.wpos[0] - x).hypot(e.wpos[1] - y) < 0.1 && (!fin || e.mach == "Idle"));
                let mut e = l.etat();
                if !e.trajet {
                    return;
                }
                if !ok {
                    e.trajet = false;
                    return e.dire("La machine s’est arrêtée en route. Regardez gSender.");
                }
            }
            let mut e = l.etat();
            e.trajet = false;
            if contour {
                e.dire("Tour terminé. Si la fraise est restée au-dessus de la pièce, vous pouvez démarrer.");
            }
        });
    }
    /// Attend d'être arrivé. Rend faux après Stop, ou si la machine reste immobile 3 s en chemin.
    pub(crate) fn arrivee(&self, ms: u64, la: impl Fn(&Etat) -> bool) -> bool {
        let (mut immobile, mut ok) = (Instant::now(), false);
        self.attendre(ms, |e| {
            if e.mach != "Idle" {
                immobile = Instant::now();
            }
            ok = la(e);
            ok || !e.trajet || e.alarme.is_some() || immobile.elapsed() > Duration::from_secs(3)
        });
        ok
    }
    /// Donne le fichier à gSender, qui le montre aussi dans sa fenêtre. Ne démarre rien.
    pub fn charger(&self, a: Arc<Apercu>) {
        self.a_part(move |l| {
            let port = {
                let mut e = l.etat();
                if !e.libre() {
                    return e.dire("La machine est occupée.");
                }
                e.port.clone().unwrap_or_default()
            };
            let nom = nom_envoye(&a.entree.nom);
            let ok = match l.adresse() {
                Some(adr) => envoyer_fichier(&adr, &port, &nom, &a.octets),
                // démonstration : pas de gSender
                None => {
                    l.etat().evenement("file:load", &[json!(crate::fichiers::latin1(&a.octets)), json!(a.octets.len()), json!(nom)]);
                    true
                }
            };
            let ok = ok && l.attendre(8000, |e| e.empreinte == a.empreinte && e.fichier.as_deref() == Some(&nom));
            l.etat().dire(if ok { format!("{nom} est chargé dans gSender.") } else { "gSender n’a pas chargé le fichier.".into() });
        });
    }
    pub fn demarrer(&self) {
        let ok = self.etat().empechement().is_none();
        if ok {
            self.cmd(json!(["gcode:start"]));
            self.verifier(|e| e.flux == "running");
        }
    }
    pub fn pause(&self) {
        self.cmd(json!(["gcode:pause"]));
        self.verifier(|e| e.flux == "paused" || e.flux == "idle");
    }
    pub fn reprendre(&self) {
        self.cmd(json!(["gcode:resume"]));
    }
    pub fn continuer(&self) {
        self.cmd(json!(["cyclestart"]));
    }
    pub fn stop(&self) {
        let mut e = self.etat();
        if std::mem::replace(&mut e.stop_en_cours, true) {
            return;
        }
        let en_marche = e.mach == "Run";
        drop(e);
        self.a_part(move |l| {
            // On freine d'abord jusqu'à l'arrêt complet : couper en plein mouvement ferait perdre la position.
            if en_marche {
                l.cmd(json!(["gcode:pause"]));
                let mut calme = 0;
                l.attendre(5000, |e| {
                    let repos = e.mach == "Idle";
                    calme = if repos || (e.mach == "Hold" && e.sous == 0) { calme + 1 } else { 0 };
                    calme > if repos { 12 } else { 1 }
                });
            }
            l.cmd(json!(["gcode:stop", {"force": true}]));
            let ok = l.attendre(3000, |e| e.flux == "idle");
            let mut e = l.etat();
            if !ok {
                e.dire("La CNC n’a pas répondu. Utilisez l’arrêt d’urgence.");
            }
            e.stop_en_cours = false;
        });
    }
    pub fn couper(&self) {
        self.cmd(json!(["reset"]));
        let mut e = self.etat();
        e.palpage = None;
        e.home_en_cours = None;
        e.home = false;
        e.fait = 0;
        e.arret = true;
    }
}

fn connecter(a: &str) -> Option<WebSocket<TcpStream>> {
    let cible = std::net::ToSocketAddrs::to_socket_addrs(a).ok()?.next()?;
    let s = TcpStream::connect_timeout(&cible, Duration::from_secs(2)).ok()?;
    let _ = s.set_nodelay(true);
    let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
    let c = WebSocketConfig::default().max_message_size(None).max_frame_size(None);
    client_with_config(format!("ws://{a}/socket.io/?EIO=4&transport=websocket"), s, Some(c)).ok().map(|x| x.0)
}

/// La seconde moitié de la liaison : elle seule écrit, l'autre seule lit.
fn ecrire(file: Receiver<String>, sortie: Arc<Mutex<Option<WebSocket<TcpStream>>>>) {
    for t in file {
        if let Some(ws) = &mut *sortie.lock().unwrap() {
            let _ = ws.send(Message::text(t));
        }
    }
}

fn ligne_jog(d: [f64; 3]) -> String {
    let axes: String = ['X', 'Y', 'Z'].iter().zip(d).filter(|x| x.1 != 0.0).map(|(a, v)| format!("{a}{v}")).collect();
    format!("$J=G21G91{axes}F{}", if d[2] != 0.0 { 100 } else { 1000 })
}
/// gSender lit le nom comme du latin-1. Un guillemet ou un retour à la ligne couperait l'envoi.
fn nom_envoye(n: &str) -> String {
    n.chars().map(|c| if matches!(c, '"' | '\\' | '%') || c.is_control() || c as u32 > 0xFF { '_' } else { c }).collect()
}
fn corps(port: &str, nom: &str, octets: &[u8]) -> (String, Vec<u8>) {
    let mut n = 0u64;
    let b = loop {
        let b = format!("----ecran-cnc-{n}");
        if !octets.windows(b.len()).any(|w| w == b.as_bytes()) {
            break b;
        }
        n += 1;
    };
    let mut v = format!("--{b}\r\nContent-Disposition: form-data; name=\"port\"\r\n\r\n{port}\r\n--{b}\r\nContent-Disposition: form-data; name=\"gcode\"; filename=\"").into_bytes();
    v.extend(nom.chars().map(|c| c as u8));
    v.extend(b"\"\r\nContent-Type: application/octet-stream\r\n\r\n");
    v.extend(octets);
    v.extend(format!("\r\n--{b}--\r\n").bytes());
    (format!("multipart/form-data; boundary={b}"), v)
}
fn envoyer_fichier(adresse: &str, port: &str, nom: &str, octets: &[u8]) -> bool {
    let (genre, v) = corps(port, nom, octets);
    let a = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(30))).proxy(None).build().new_agent();
    a.post(format!("http://{adresse}/api/file")).header("Content-Type", genre).send(&v[..]).is_ok()
}
fn lire_json(url: &str) -> Option<Value> {
    let a = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(4))).proxy(None).build().new_agent();
    serde_json::from_str(&a.get(url).call().ok()?.body_mut().read_to_string().ok()?).ok()
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn lignes_et_envoi() {
        assert_eq!(ligne_jog([10.0, 0.0, 0.0]), "$J=G21G91X10F1000");
        assert_eq!(ligne_jog([-0.1, 0.1, 0.0]), "$J=G21G91X-0.1Y0.1F1000");
        assert_eq!(ligne_jog([0.0, 0.0, -1.0]), "$J=G21G91Z-1F100");
        assert_eq!(nom_envoye("pièce \"1\"\n€.nc"), "pièce _1___.nc");
        let (genre, v) = corps("/dev/x", "é.nc", b"----ecran-cnc-0\nG0 X1");
        assert!(genre.ends_with("----ecran-cnc-1"));
        assert!(v.windows(14).any(|w| w == b"filename=\"\xE9.nc"));
    }
}
