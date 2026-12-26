//! CNC de démonstration (`ecran-cnc --demo`) : aucune machine, aucun réseau.

use crate::gsender::{Prise, FICHIER_SIMULE};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

const COURSES: [(f64, f64); 3] = [(0.0, 295.0), (-166.0, 0.0), (-72.0, 0.0)];
const PLAQUE: f64 = -57.4;

fn programme() -> String {
    let mut g = String::from("G90 G21\nM3 S12000\nG0 X0 Y0 Z5\n");
    for passe in 1..=4 {
        let z = -0.6 * passe as f64;
        g += &format!("G0 X5 Y5\nG1 Z{z} F200\nG1 X55 F900\nG2 X60 Y10 I0 J5\nG1 Y35\nG3 X55 Y40 I-5 J0\nG1 X5\nG1 Y5\nG0 Z3\nG0 X40 Y22\nG1 Z{z}\nG2 X40 Y22 I-10 J0\nG2 X35 Y22 I-7.5 J0\nG0 Z3\n");
    }
    g + "G28 G91 Z0\nM5\nM30\n"
}

struct Cnc {
    pos: [f64; 3],
    zero: [f64; 3],
    etat: &'static str,
    file: VecDeque<([f64; 3], f64, &'static str)>,
    contact: bool,
    pause: bool,
}

pub fn tourner(prise: Prise) {
    let dire = |n: &str, a: Value| prise.emettre(n, a.as_array().map_or(&[], Vec::as_slice));
    let mut c = Cnc {
        pos: [120.0, -60.0, -20.0],
        zero: [70.0, -120.0, -58.0],
        etat: "Idle",
        file: Default::default(),
        contact: false,
        pause: false,
    };
    {
        let mut e = prise.etat();
        (e.lien, e.port) = (true, Some("demo".into()));
    }
    let g = programme();
    dire("file:load", json!([g, g.len(), "Exemple.nc"]));
    let mut regl = serde_json::Map::new();
    for (k, v) in [
        (20, "1"),
        (21, "1"),
        (22, "1"),
        (23, "1"),
        (24, "25"),
        (25, "500"),
        (27, "1"),
        (30, "12000"),
        (100, "800"),
        (101, "800"),
        (102, "800"),
        (110, "2000"),
        (111, "2000"),
        (112, "100"),
        (120, "50"),
        (121, "50"),
        (122, "10"),
        (130, "295"),
        (131, "166"),
        (132, "72"),
    ] {
        regl.insert(format!("${k}"), json!(v));
    }
    dire("controller:settings", json!(["Grbl", { "settings": regl }]));
    let (mut debut, mut depuis_contact, mut lignes, mut dernier) =
        (None::<Instant>, None::<Instant>, 0.0, Instant::now());
    let total = g.lines().count() as f64;
    loop {
        while let Some(v) = prise.recevoir() {
            if v[0] == FICHIER_SIMULE {
                dire("file:load", json!([v[2], v[2].as_str().map_or(0, str::len), v[1]]));
                continue;
            }
            match v[2].as_str().unwrap_or("") {
                "homing" => {
                    c.etat = "Home";
                    c.file = [([c.pos[0], c.pos[1], 0.0], 2400.0, "Home"), ([0.0; 3], 4000.0, "Home")].into();
                }
                "reset" => {
                    c.file.clear();
                    c.etat = if c.etat == "Home" { "Alarm" } else { "Idle" };
                }
                "jog:cancel" => c.file.clear(),
                "gcode:start" => {
                    dire("workflow:state", json!(["running"]));
                    debut = Some(Instant::now());
                    lignes = 0.0;
                    c.pause = false;
                }
                "gcode:pause" => {
                    c.pause = true;
                    dire("workflow:state", json!(["paused"]));
                }
                "gcode:resume" => {
                    c.pause = false;
                    dire("workflow:state", json!(["running"]));
                }
                "gcode:stop" => {
                    debut = None;
                    c.file.clear();
                    c.pause = false;
                    dire("workflow:state", json!(["idle"]));
                }
                "gcode" => {
                    let l: Vec<String> = match &v[3] {
                        Value::Array(a) => a.iter().filter_map(|x| x.as_str().map(Into::into)).collect(),
                        x => vec![x.as_str().unwrap_or("").into()],
                    };
                    c.executer(&l.join("\n"), &dire);
                }
                _ => {}
            }
        }
        let dt = dernier.elapsed().as_secs_f64();
        dernier = Instant::now();
        if let (Some(d), false) = (debut, c.pause) {
            lignes += total * dt / 45.0;
            let r = (lignes / total) as f32;
            if let Some(s) = prise.etat().contenu.trajet.iter().find(|s| s.rang >= r) {
                c.pos = [0, 1, 2].map(|i| c.zero[i] + s.b[i] as f64);
            }
            let fini = lignes >= total;
            let ms = d.elapsed().as_millis() as f64;
            dire(
                "sender:status",
                json!([{"name":"Exemple.nc","total":total,"received":lignes.min(total).floor(),"startTime":1.0,"finishTime":if fini { ms } else { 0.0 },"timeRunning":ms,"remainingTime":45.0*(1.0-lignes/total),"estimatedTime":45}]),
            );
            if fini {
                debut = None;
                dire("workflow:state", json!(["idle"]));
            }
        }
        if !c.pause {
            c.avancer(dt, &dire);
        }
        // la cale touche la fraise toute seule pendant l'essai du contact
        let essai = {
            let e = prise.etat();
            e.fait == 4 && e.essai_contact < 2
        };
        let t = *depuis_contact.get_or_insert_with(Instant::now);
        if !essai {
            depuis_contact = None;
        }
        c.contact = essai && (2.5..4.5).contains(&t.elapsed().as_secs_f64());
        let nom = match () {
            _ if c.pause => "Hold",
            _ if debut.is_some() => "Run",
            _ => c.etat,
        };
        let w = [0, 1, 2].map(|i| c.pos[i] - c.zero[i]);
        let xyz = |p: [f64; 3]| json!({"x":p[0],"y":p[1],"z":p[2]});
        dire(
            "controller:state",
            json!(["Grbl", {"status":{"activeState":nom,"subState":0,"mpos":xyz(c.pos),"wpos":xyz(w),"wco":xyz(c.zero),"probeActive":c.contact,"alarmCode":6}}]),
        );
        prise.etat().verifier_palpage();
        std::thread::sleep(Duration::from_millis(60));
    }
}

impl Cnc {
    fn avancer(&mut self, dt: f64, dire: &dyn Fn(&str, Value)) {
        let Some(&(but, vitesse, nom)) = self.file.front() else {
            if self.etat != "Alarm" {
                self.etat = "Idle";
            }
            return;
        };
        self.etat = nom;
        let d = [0, 1, 2].map(|i| but[i] - self.pos[i]);
        let l = d.iter().map(|v| v * v).sum::<f64>().sqrt();
        let pas = vitesse / 60.0 * dt;
        if l > pas {
            self.pos = [0, 1, 2].map(|i| self.pos[i] + d[i] * pas / l);
            return;
        }
        self.pos = but;
        self.file.pop_front();
        if nom == "Home" && self.file.is_empty() {
            dire("serialport:read", json!(["ok"]));
        }
    }
    fn executer(&mut self, g: &str, dire: &dyn Fn(&str, Value)) {
        let mut but = self.file.back().map_or(self.pos, |f| f.0);
        if g.contains("G38.2") {
            but[2] = PLAQUE;
            self.file.push_back((but, 150.0, "Run"));
            dire("serialport:read", json!([format!("[PRB:{:.3},{:.3},{PLAQUE:.3}:1]", but[0], but[1])]));
            self.zero[2] = PLAQUE - 1.6;
            but[2] = PLAQUE + 10.0;
            self.file.push_back((but, 600.0, "Run"));
        } else if g.starts_with("G10") {
            (self.zero[0], self.zero[1]) = (self.pos[0], self.pos[1]);
        } else if g.starts_with("$J=G21G90G53") {
            but[2] = -1.0;
            self.file.push_back((but, 1500.0, "Jog"));
        } else if let Some((x, y)) = g.strip_prefix("$J=G21G90X").and_then(|j| j.split_once('F')?.0.split_once('Y')) {
            let v = |t: &str| t.parse::<f64>().unwrap_or(0.0);
            self.file.push_back(([self.zero[0] + v(x), self.zero[1] + v(y), but[2]], 2500.0, "Jog"));
        } else if let Some(j) = g.strip_prefix("$J=G21G91") {
            for (i, axe) in ['X', 'Y', 'Z'].into_iter().enumerate() {
                let Some((_, v)) = j.split_once(axe) else { continue };
                but[i] +=
                    v.split(|c: char| c.is_ascii_uppercase()).next().and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
                if but[i] < COURSES[i].0 || but[i] > COURSES[i].1 {
                    return dire("error", json!([{"type":"ERROR","code":15}]));
                }
            }
            self.file.push_back((but, if j.contains('Z') { 300.0 } else { 1500.0 }, "Jog"));
        }
    }
}
