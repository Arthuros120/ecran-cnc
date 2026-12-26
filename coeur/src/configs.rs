//! Configurations enregistrées, en versions numérotées. Une version n'est jamais modifiée ni effacée d'ici.
//! Même dossier et même format que la version 1 de l'écran.

use crate::etat::{fr, num, Reglages};
use serde_json::{json, Map, Value};
use std::fs::{create_dir_all, read_to_string, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Clone, PartialEq, Debug)]
pub struct Config {
    pub reglages: Reglages,
    pub zero: Option<[f64; 2]>,
}
#[derive(Clone, Debug)]
pub struct Version {
    pub numero: u32,
    pub date: String,
    pub fichier: String,
    pub config: Config,
}
pub enum Resultat {
    Enregistree(u32),
    DejaLa,
}

static VERROU: Mutex<()> = Mutex::new(());

pub fn dossier() -> PathBuf {
    std::env::var_os("CONFIGS_CNC")
        .map(PathBuf::from)
        .unwrap_or_else(|| crate::reglages::maison().join("configurations-cnc"))
}

pub fn versions(d: &Path) -> io::Result<Vec<Version>> {
    let j = match read_to_string(d.join("versions.jsonl")) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(vec![]),
        r => r?,
    };
    j.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| lire(l).ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "journal illisible")))
        .collect()
}
fn lire(l: &str) -> Option<Version> {
    let v: Value = serde_json::from_str(l).ok()?;
    Some(Version {
        numero: v["numero"].as_u64()? as u32,
        date: v["date"].as_str()?.into(),
        fichier: v["fichier"].as_str()?.into(),
        config: Config {
            reglages: v["reglages"]
                .as_object()?
                .iter()
                .map(|(k, v)| Some((k.strip_prefix('$')?.parse().ok()?, v.as_str()?.to_string())))
                .collect::<Option<_>>()?,
            zero: v["zero"].is_object().then(|| [num(&v["zero"]["x"]), num(&v["zero"]["y"])]),
        },
    })
}

fn valide(c: &Config) -> bool {
    (20..=200).contains(&c.reglages.len()) && c.reglages.values().all(|v| v.parse::<f64>().is_ok_and(f64::is_finite))
}

/// `date` : AAAA-MM-JJTHH:MM, heure locale.
pub fn enregistrer(d: &Path, c: &Config, date: &str) -> io::Result<Resultat> {
    let _garde = VERROU.lock();
    if !valide(c) {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "réglages incomplets"));
    }
    create_dir_all(d)?;
    let l = versions(d)?;
    if l.last().is_some_and(|v| ecarts(&v.config, c).is_empty()) {
        return Ok(Resultat::DejaLa);
    }
    let n = l.last().map_or(1, |v| v.numero + 1);
    let fichier = format!("config-{n:03}_{}.json", date.replace('T', "_").replace(':', "h"));
    // format attendu par gSender : Config > Import. $22 passe avant $20, que la carte refuse sinon.
    let mut ordre: Vec<_> = c.reglages.iter().collect();
    ordre.sort_by_key(|(k, _)| if **k == 22 { 39 } else { **k * 2 });
    let corps: Vec<String> = ordre.iter().map(|(k, v)| format!("  \"${k}\": {}", json!(v))).collect();
    ecrire(&d.join(&fichier), &format!("{{\n{}\n}}\n", corps.join(",\n")), true)?;
    let r: Map<String, Value> = c.reglages.iter().map(|(k, v)| (format!("${k}"), json!(v))).collect();
    let zero = c.zero.map(|z| json!({"x": (z[0] * 1000.0).round() / 1000.0, "y": (z[1] * 1000.0).round() / 1000.0}));
    let v = json!({"numero": n, "date": date, "fichier": fichier, "reglages": r, "zero": zero});
    ecrire(&d.join("versions.jsonl"), &format!("{v}\n"), false)?;
    Ok(Resultat::Enregistree(n))
}
fn ecrire(p: &Path, t: &str, neuf: bool) -> io::Result<()> {
    let mut o = OpenOptions::new();
    let mut f = if neuf { o.write(true).create_new(true) } else { o.append(true).create(true) }.open(p)?;
    f.write_all(t.as_bytes())?;
    f.sync_all()
}

fn nom(k: u32) -> String {
    let n = match k {
        1 => "Maintien des moteurs",
        3 => "Sens des moteurs",
        13 => "Unités",
        20 => "Limites logicielles",
        21 => "Fins de course",
        22 => "Home",
        23 => "Sens du Home",
        24 => "Home, vitesse lente",
        25 => "Home, vitesse rapide",
        27 => "Home, recul",
        30 => "Broche, tr/min maxi",
        31 => "Broche, tr/min mini",
        32 => "Mode laser",
        100 => "Pas par mm X",
        101 => "Pas par mm Y",
        102 => "Pas par mm Z",
        110 => "Vitesse maxi X",
        111 => "Vitesse maxi Y",
        112 => "Vitesse maxi Z",
        120 => "Accélération X",
        121 => "Accélération Y",
        122 => "Accélération Z",
        130 => "Course X",
        131 => "Course Y",
        132 => "Course Z",
        _ => return format!("Réglage ${k}"),
    };
    format!("{n} (${k})")
}
fn val(v: Option<&String>) -> String {
    match v.map(|v| v.parse::<f64>()) {
        None => "absent".into(),
        Some(Ok(n)) => n.to_string().replace('.', ",").replace('-', "\u{2212}"),
        Some(Err(_)) => v.unwrap().clone(),
    }
}
/// Ce qui change de `a` vers `b` : nom, avant, après.
pub fn ecarts(a: &Config, b: &Config) -> Vec<[String; 3]> {
    let mut r = Vec::new();
    let mut cles: Vec<u32> = a.reglages.keys().chain(b.reglages.keys()).copied().collect();
    cles.sort();
    cles.dedup();
    for k in cles {
        let (x, y) = (a.reglages.get(&k), b.reglages.get(&k));
        if val(x) != val(y) {
            r.push([nom(k), val(x), val(y)]);
        }
    }
    for (i, axe) in ['X', 'Y'].into_iter().enumerate() {
        let n = format!("Zéro {axe} de la pièce");
        match (a.zero, b.zero) {
            (None, Some(z)) => r.push([n, "non noté".into(), fr(z[i], 2)]),
            (Some(x), Some(z)) if (x[i] - z[i]).abs() >= 0.01 => r.push([n, fr(x[i], 2), fr(z[i], 2)]),
            _ => {}
        }
    }
    r
}
/// « 25 déc. 2026, 11h02 »
pub fn quand(iso: &str) -> String {
    let n: Vec<usize> = iso.split(['-', 'T', ':']).filter_map(|x| x.parse().ok()).collect();
    let mois = ["janv.", "févr.", "mars", "avril", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc."];
    match n[..] {
        [a, m @ 1..=12, j, h, mn, ..] => format!("{j} {} {a}, {h}h{mn:02}", mois[m - 1]),
        _ => iso.into(),
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn versions_numerotees() {
        let d = std::env::temp_dir().join(format!("cnc-{}", std::process::id()));
        let mut c = Config {
            reglages: (100..120)
                .map(|k| (k, "1.000".to_string()))
                .chain([(20, "1".into()), (22, "1".into())])
                .collect(),
            zero: Some([145.0, -20.5]),
        };
        assert!(matches!(enregistrer(&d, &c, "2026-12-25T11:02").unwrap(), Resultat::Enregistree(1)));
        assert!(matches!(enregistrer(&d, &c, "2026-12-25T11:03").unwrap(), Resultat::DejaLa));
        c.reglages.insert(112, "120.000".into());
        assert!(matches!(enregistrer(&d, &c, "2026-12-26T09:05").unwrap(), Resultat::Enregistree(2)));
        let v = versions(&d).unwrap();
        assert_eq!(v.len(), 2);
        assert_eq!(v[1].fichier, "config-002_2026-12-26_09h05.json");
        assert_eq!(
            ecarts(&v[0].config, &v[1].config),
            vec![["Vitesse maxi Z ($112)".to_string(), "1".into(), "120".into()]]
        );
        let t = read_to_string(d.join(&v[1].fichier)).unwrap();
        assert!(t.find("$22").unwrap() < t.find("$20").unwrap());
        assert_eq!(quand(&v[0].date), "25 déc. 2026, 11h02");
        c.reglages.insert(112, "abc".into());
        assert!(enregistrer(&d, &c, "2026-12-26T09:06").is_err());
        std::fs::remove_dir_all(d).unwrap();
    }
}
