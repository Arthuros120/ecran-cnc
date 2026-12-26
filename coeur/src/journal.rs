//! Le journal de bord : ce qui est arrivé à la machine, daté, gardé sur le Pi.
//!
//! Le cœur regarde l'état quelques fois par seconde et note ce qui a changé : connexion, alarme, usinage, message.
//! Le journal se lit sur l'écran, et sur un téléphone le temps que sa page est ouverte ([`Service`]).

use crate::etat::{fr, Etat, Flux};
use chrono::{Local, TimeZone};
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Nombre de lignes gardées.
const GARDE: usize = 400;
/// Au-delà, le fichier est réécrit avec les seules lignes gardées.
const TROP: u64 = 200_000;
/// Port de la page du journal pour un téléphone.
pub const PORT: u16 = 8101;

#[derive(Clone, Debug, PartialEq)]
pub struct Ligne {
    /// Secondes depuis 1970.
    pub quand: u64,
    pub texte: String,
}
impl Ligne {
    /// « 26/12 14:35 », à l'heure du Pi.
    pub fn date(&self) -> String {
        match Local.timestamp_opt(self.quand as i64, 0).single() {
            Some(d) => d.format("%d/%m %H:%M").to_string(),
            None => String::new(),
        }
    }
}

pub fn chemin() -> PathBuf {
    crate::reglages::chemin().with_file_name("journal.txt")
}

/// Les lignes en mémoire, et le fichier où elles sont aussi écrites (aucun avec une machine simulée).
#[derive(Default)]
pub struct Journal {
    fichier: Option<PathBuf>,
    lignes: VecDeque<Ligne>,
}

impl Journal {
    /// Relit ce que le fichier contient déjà. Un fichier absent ou abîmé donne un journal vide : rien ne s'arrête pour ça.
    pub fn ouvrir(fichier: &Path) -> Self {
        let lu = std::fs::read(fichier).unwrap_or_default();
        let mut lignes: VecDeque<Ligne> = String::from_utf8_lossy(&lu)
            .lines()
            .filter_map(|l| {
                let (quand, texte) = l.split_once('\t')?;
                Some(Ligne { quand: quand.parse().ok()?, texte: texte.into() })
            })
            .collect();
        while lignes.len() > GARDE {
            lignes.pop_front();
        }
        let j = Journal { fichier: Some(fichier.into()), lignes };
        if lu.len() as u64 > TROP {
            j.reecrire();
        }
        j
    }
    fn reecrire(&self) {
        let Some(f) = &self.fichier else { return };
        let texte: String = self.lignes.iter().map(|l| format!("{}\t{}\n", l.quand, l.texte)).collect();
        let _ = std::fs::write(f, texte);
    }

    pub fn noter(&mut self, texte: impl Into<String>) {
        let quand = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        self.noter_a(quand, texte.into());
    }
    fn noter_a(&mut self, quand: u64, texte: String) {
        let texte = texte.replace(['\n', '\r', '\t'], " ");
        if let Some(f) = &self.fichier {
            if let Some(d) = f.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            if let Ok(mut s) = std::fs::OpenOptions::new().create(true).append(true).open(f) {
                let _ = writeln!(s, "{quand}\t{texte}");
            }
        }
        self.lignes.push_back(Ligne { quand, texte });
        if self.lignes.len() > GARDE {
            self.lignes.pop_front();
            if self.fichier.as_ref().and_then(|f| f.metadata().ok()).is_some_and(|m| m.len() > TROP) {
                self.reecrire();
            }
        }
    }
    /// Les lignes, la plus récente d'abord.
    pub fn lignes(&self) -> Vec<Ligne> {
        self.lignes.iter().rev().cloned().collect()
    }
    /// Le journal en texte simple, le plus récent d'abord.
    pub fn texte(&self) -> String {
        let mut t = format!("Journal de bord de la CNC (écran {})\n\n", env!("CARGO_PKG_VERSION"));
        for l in self.lignes.iter().rev() {
            t += &format!("{}  {}\n", l.date(), l.texte);
        }
        t
    }
}

/// Ce que le journal regarde dans l'état.
#[derive(Clone, PartialEq, Default)]
pub struct Resume {
    lien: bool,
    port: Option<String>,
    alarme: Option<String>,
    flux: Flux,
    fichier: Option<String>,
    home: bool,
    /// Nom du fichier terminé et durée de l'usinage, en millisecondes.
    fini: Option<(String, f64)>,
    avis: Option<String>,
}
impl Resume {
    pub fn de(e: &Etat) -> Self {
        Resume {
            lien: e.lien,
            port: e.port.clone(),
            alarme: e.alarme.clone(),
            flux: e.flux,
            fichier: e.fichier.clone(),
            home: e.home,
            fini: e.fini.clone(),
            avis: e.avis.as_ref().map(|a| a.0.clone()),
        }
    }
}

fn duree(s: f64) -> String {
    let s = s.max(0.0);
    if s < 90.0 {
        format!("{} s", fr(s, 0))
    } else {
        format!("{} min", fr(s / 60.0, 0))
    }
}

/// Les lignes à écrire quand l'état passe de `a` à `b`.
pub fn changements(a: &Resume, b: &Resume) -> Vec<String> {
    let mut l = Vec::new();
    let nom = |f: &Option<String>| f.clone().unwrap_or_else(|| "sans nom".into());
    if a.lien != b.lien {
        l.push(if b.lien { "gSender répond.".into() } else { "gSender ne répond plus.".into() });
    }
    if a.port != b.port {
        l.push(match &b.port {
            Some(p) => format!("CNC connectée ({}).", p.rsplit('/').next().unwrap_or(p)),
            None => "CNC déconnectée.".into(),
        });
    }
    if a.alarme != b.alarme {
        l.push(match b.alarme.as_deref() {
            Some("?") => "Alarme.".into(),
            Some(x) => format!("Alarme {x}."),
            None => "Alarme levée.".into(),
        });
    }
    if !a.home && b.home {
        l.push("Home fait.".into());
    }
    if a.flux != b.flux {
        match (a.flux, b.flux) {
            (Flux::Idle, Flux::Idle) => {}
            (Flux::Idle, _) => l.push(format!("Usinage démarré : {}.", nom(&b.fichier))),
            (_, Flux::Paused) => l.push("Usinage en pause.".into()),
            (Flux::Paused, Flux::Running) => l.push("Usinage repris.".into()),
            (_, Flux::Idle) if b.fini.is_none() => {
                l.push(format!("Usinage arrêté avant la fin : {}.", nom(&a.fichier)))
            }
            _ => {}
        }
    }
    if a.fini != b.fini {
        if let Some((f, s)) = &b.fini {
            l.push(format!("Usinage terminé : {f}, en {}.", duree(*s / 1000.0)));
        }
    }
    if a.avis != b.avis {
        if let Some(t) = &b.avis {
            l.push(format!("Message : {t}"));
        }
    }
    l
}

/// La page du journal pour un téléphone, servie tant que cette valeur existe.
pub struct Service(Arc<AtomicBool>);
impl Drop for Service {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}
impl Service {
    /// Rien si le port est pris. La page est en lecture seule : quoi qu'on demande, elle rend le journal.
    pub fn ouvrir(journal: Arc<Mutex<Journal>>) -> Option<Service> {
        let prise = TcpListener::bind(("0.0.0.0", PORT)).ok()?;
        prise.set_nonblocking(true).ok()?;
        let fin = Arc::new(AtomicBool::new(false));
        let f = fin.clone();
        std::thread::spawn(move || {
            while !f.load(Ordering::Relaxed) {
                let Ok((mut s, _)) = prise.accept() else {
                    std::thread::sleep(Duration::from_millis(100));
                    continue;
                };
                let _ = s.set_nonblocking(false);
                let _ = s.set_read_timeout(Some(Duration::from_millis(500)));
                let _ = s.set_write_timeout(Some(Duration::from_secs(2)));
                let _ = s.read(&mut [0u8; 2048]);
                let texte = journal.lock().unwrap_or_else(|p| p.into_inner()).texte();
                let _ = write!(
                    s,
                    "HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{texte}",
                    texte.len()
                );
            }
        });
        Some(Service(fin))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r() -> Resume {
        Resume { lien: true, port: Some("/dev/ttyUSB0".into()), ..Default::default() }
    }

    #[test]
    fn une_seance() {
        let rien = Resume::default();
        assert_eq!(changements(&rien, &r()), ["gSender répond.", "CNC connectée (ttyUSB0)."]);
        assert!(changements(&r(), &r()).is_empty());
        let home = Resume { home: true, ..r() };
        assert_eq!(changements(&r(), &home), ["Home fait."]);
        let marche = Resume { flux: Flux::Running, fichier: Some("a.nc".into()), ..home.clone() };
        assert_eq!(changements(&home, &marche), ["Usinage démarré : a.nc."]);
        let pause = Resume { flux: Flux::Paused, ..marche.clone() };
        assert_eq!(changements(&marche, &pause), ["Usinage en pause."]);
        assert_eq!(changements(&pause, &marche), ["Usinage repris."]);
        let fini = Resume { flux: Flux::Idle, fini: Some(("a.nc".into(), 754_000.0)), ..marche.clone() };
        assert_eq!(changements(&marche, &fini), ["Usinage terminé : a.nc, en 13 min."]);
        let arrete = Resume { flux: Flux::Idle, ..marche.clone() };
        assert_eq!(changements(&marche, &arrete), ["Usinage arrêté avant la fin : a.nc."]);
    }

    #[test]
    fn alarme_et_coupure() {
        let alarme = Resume { alarme: Some("1".into()), ..r() };
        assert_eq!(changements(&r(), &alarme), ["Alarme 1."]);
        assert_eq!(changements(&alarme, &r()), ["Alarme levée."]);
        let coupe = Resume { port: None, ..r() };
        assert_eq!(changements(&r(), &coupe), ["CNC déconnectée."]);
        let avis = Resume { avis: Some("La machine est occupée.".into()), ..r() };
        assert_eq!(changements(&r(), &avis), ["Message : La machine est occupée."]);
    }

    #[test]
    fn garde_sur_le_disque() {
        let d = std::env::temp_dir().join(format!("journal-essai-{}", std::process::id()));
        let f = d.join("journal.txt");
        let _ = std::fs::remove_file(&f);
        let mut j = Journal::ouvrir(&f);
        for i in 0..GARDE + 5 {
            j.noter_a(1_800_000_000 + i as u64, format!("ligne\t{i}\nsuite"));
        }
        assert_eq!(j.lignes().len(), GARDE);
        assert_eq!(j.lignes()[0].texte, format!("ligne {} suite", GARDE + 4));
        let relu = Journal::ouvrir(&f);
        assert_eq!(relu.lignes(), j.lignes());
        assert!(relu.texte().contains("suite"));
        // un fichier abîmé ne casse rien
        std::fs::write(&f, [0xff, 0xfe, b'\n', b'x', b'\n']).unwrap();
        assert!(Journal::ouvrir(&f).lignes().is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }
}
