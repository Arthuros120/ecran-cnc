//! Paramètres de l'écran (pas ceux de la CNC), gardés dans ~/.config/ecran-cnc/parametres.json.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// Ce qui dépend de la machine et de ses accessoires. Tout est facultatif dans `parametres.json`, sous la clé
/// `machine` ; une valeur absente, illisible ou hors des bornes garde la valeur par défaut.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Mesures {
    /// Épaisseur de la cale de palpage, en mm.
    pub cale: f64,
    /// Descente maximale du palpage, en mm.
    pub descente_palpage: f64,
    /// Vitesse de la première descente du palpage, en mm/min.
    pub vitesse_palpage: f64,
    /// Vitesse de la seconde descente, lente, qui donne la mesure, en mm/min.
    pub vitesse_palpage_lente: f64,
    /// Vitesse des déplacements à la main en X et Y, en mm/min.
    pub vitesse_xy: f64,
    /// Vitesse des déplacements à la main en Z, en mm/min.
    pub vitesse_z: f64,
    /// Vitesse du contour et du retour au zéro, en mm/min.
    pub vitesse_trajet: f64,
    /// Marge gardée entre la butée mesurée et la limite proposée, en mm.
    pub marge_limites: f64,
}
impl Default for Mesures {
    fn default() -> Self {
        Mesures {
            cale: 1.6,
            descente_palpage: 15.0,
            vitesse_palpage: 100.0,
            vitesse_palpage_lente: 40.0,
            vitesse_xy: 1000.0,
            vitesse_z: 100.0,
            vitesse_trajet: 1500.0,
            marge_limites: 2.0,
        }
    }
}
impl Mesures {
    /// Nom dans le fichier, plus petite et plus grande valeur acceptées.
    pub const BORNES: [(&'static str, f64, f64); 8] = [
        ("cale", 0.1, 50.0),
        ("descente_palpage", 3.0, 50.0),
        ("vitesse_palpage", 10.0, 300.0),
        ("vitesse_palpage_lente", 5.0, 100.0),
        ("vitesse_xy", 50.0, 5000.0),
        ("vitesse_z", 20.0, 2000.0),
        ("vitesse_trajet", 50.0, 5000.0),
        ("marge_limites", 0.5, 20.0),
    ];
    pub fn lire(v: &Value) -> Self {
        let mut m = Mesures::default();
        let champs = [
            &mut m.cale,
            &mut m.descente_palpage,
            &mut m.vitesse_palpage,
            &mut m.vitesse_palpage_lente,
            &mut m.vitesse_xy,
            &mut m.vitesse_z,
            &mut m.vitesse_trajet,
            &mut m.marge_limites,
        ];
        for (champ, (nom, min, max)) in champs.into_iter().zip(Self::BORNES) {
            if let Some(x) = v[nom].as_f64().filter(|x| (min..=max).contains(x)) {
                *champ = x;
            }
        }
        m
    }
}

#[derive(Clone, PartialEq)]
pub struct Parametres {
    /// Lu sous la clé `machine`. Ne se change pas à l'écran : le fichier est réécrit tel quel.
    pub machine: Mesures,
    /// Les deux lignes de l'écran de démarrage (clé `enseigne`). Vide : pas d'écran de démarrage.
    pub enseigne: Option<[String; 2]>,
    /// « propriétaire/dépôt » GitHub d'où viennent les mises à jour (clé `depot`), pour une version dérivée.
    pub depot: Option<String>,
    /// Minutes sans toucher l'écran avant la veille ; 0 = jamais.
    pub veille: u32,
    pub veille_3d: bool,
    pub anime: bool,
    pub maj_auto: bool,
    /// « hôte:port » de gSender. Vide : trouvé tout seul.
    pub gsender: Option<String>,
    /// Page de la caméra. Vide : le port 8889 de l'hôte de gSender.
    pub camera: Option<String>,
    /// Dossiers où chercher les fichiers G-code. Vide : le dossier personnel.
    pub dossiers: Vec<PathBuf>,
    /// Qui appeler en cas de doute.
    pub contact: Option<String>,
    /// Ce que le fichier contient d'autre : réécrit tel quel.
    autres: serde_json::Map<String, Value>,
    /// Le fichier existait mais ne se lisait pas.
    illisible: bool,
}

pub fn maison() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
}
pub fn chemin() -> PathBuf {
    std::env::var_os("PARAMETRES_ECRAN_CNC")
        .map(PathBuf::from)
        .unwrap_or_else(|| maison().join(".config/ecran-cnc/parametres.json"))
}

const CLES: [&str; 8] = ["veille", "veille_3d", "anime", "maj_auto", "gsender", "camera", "contact", "dossiers"];

impl Parametres {
    pub fn lire() -> Self {
        Self::lire_de(&chemin())
    }
    pub fn ecrire(&self) -> std::io::Result<()> {
        self.ecrire_dans(&chemin())
    }
    pub fn dossiers_gcode(&self) -> Vec<PathBuf> {
        if self.dossiers.is_empty() {
            vec![maison()]
        } else {
            self.dossiers.clone()
        }
    }

    /// Un fichier absent ou illisible donne les réglages par défaut.
    fn lire_de(p: &Path) -> Self {
        let lu = std::fs::read_to_string(p).ok();
        let v: Value =
            lu.as_deref().and_then(|t| serde_json::from_str(t).ok()).filter(Value::is_object).unwrap_or_default();
        let t = |c: &str| v[c].as_str().filter(|s| !s.is_empty()).map(String::from);
        let b = |c: &str| v[c].as_bool().unwrap_or(true);
        let enseigne = match &v["enseigne"] {
            Value::Null => Some(["HAMELIN".to_string(), "Engineering".to_string()]),
            Value::Array(a) if !a.is_empty() => {
                let l = |i: usize| a.get(i).and_then(Value::as_str).unwrap_or("").chars().take(24).collect::<String>();
                Some([l(0), l(1)]).filter(|e| !e[0].trim().is_empty())
            }
            Value::String(s) if !s.trim().is_empty() => Some([s.chars().take(24).collect(), String::new()]),
            _ => None,
        };
        let depot = t("depot").filter(|d| {
            let ok = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
            d.split_once('/').is_some_and(|(a, b)| ok(a) && ok(b))
        });
        Parametres {
            machine: Mesures::lire(&v["machine"]),
            enseigne,
            depot,
            veille: v["veille"].as_u64().unwrap_or(10) as u32,
            veille_3d: b("veille_3d"),
            anime: b("anime"),
            maj_auto: b("maj_auto"),
            gsender: t("gsender"),
            camera: t("camera"),
            contact: t("contact"),
            dossiers: v["dossiers"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|d| d.as_str().map(PathBuf::from))
                .collect(),
            autres: v
                .as_object()
                .into_iter()
                .flatten()
                .filter(|(k, _)| !CLES.contains(&k.as_str()))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
            illisible: lu.is_some() && !v.is_object(),
        }
    }
    /// Écrit d'abord à côté, puis remplace : une coupure de courant ne laisse jamais un fichier à moitié écrit.
    fn ecrire_dans(&self, p: &Path) -> std::io::Result<()> {
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d)?;
        }
        if self.illisible && p.exists() {
            // écrit à la main et abîmé : on le met de côté au lieu de l'écraser
            std::fs::rename(p, p.with_extension("json.illisible"))?;
        }
        let mut v = self.autres.clone();
        let connus = json!({"veille": self.veille, "veille_3d": self.veille_3d, "anime": self.anime, "maj_auto": self.maj_auto, "gsender": self.gsender, "camera": self.camera, "contact": self.contact, "dossiers": self.dossiers});
        v.extend(connus.as_object().cloned().unwrap_or_default());
        let tmp = p.with_extension("tmp");
        std::fs::write(&tmp, format!("{:#}\n", Value::Object(v)))?;
        std::fs::rename(tmp, p)
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn mesures_de_la_machine() {
        // rien d'écrit : les valeurs de toujours
        let d = Mesures::default();
        assert_eq!(Mesures::lire(&Value::Null), d);
        assert_eq!((d.cale, d.descente_palpage, d.vitesse_palpage, d.vitesse_palpage_lente), (1.6, 15.0, 100.0, 40.0));
        assert_eq!((d.vitesse_xy, d.vitesse_z, d.vitesse_trajet, d.marge_limites), (1000.0, 100.0, 1500.0, 2.0));
        // une valeur bonne est prise, une valeur folle ou mal écrite est ignorée
        let m =
            Mesures::lire(&json!({"cale": 15, "vitesse_palpage": 5000, "vitesse_xy": "vite", "marge_limites": 3.5}));
        assert_eq!((m.cale, m.vitesse_palpage, m.vitesse_xy, m.marge_limites), (15.0, 100.0, 1000.0, 3.5));
        // chaque valeur par défaut tient dans ses bornes
        let v = [
            d.cale,
            d.descente_palpage,
            d.vitesse_palpage,
            d.vitesse_palpage_lente,
            d.vitesse_xy,
            d.vitesse_z,
            d.vitesse_trajet,
            d.marge_limites,
        ];
        assert!(v.iter().zip(Mesures::BORNES).all(|(x, (_, a, b))| (a..=b).contains(x)));
    }
    #[test]
    fn enseigne_et_depot() {
        let d = std::env::temp_dir().join(format!("ecran-cnc-enseigne-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("parametres.json");
        let lire = |t: &str| {
            std::fs::write(&p, t).unwrap();
            Parametres::lire_de(&p)
        };
        assert_eq!(lire("{}").enseigne, Some(["HAMELIN".into(), "Engineering".into()]));
        assert_eq!(
            lire(r#"{"enseigne": ["ATELIER", "du coin"]}"#).enseigne,
            Some(["ATELIER".into(), "du coin".into()])
        );
        assert_eq!(lire(r#"{"enseigne": "ATELIER"}"#).enseigne, Some(["ATELIER".into(), String::new()]));
        assert_eq!(lire(r#"{"enseigne": ""}"#).enseigne, None);
        assert_eq!(lire(r#"{"enseigne": false}"#).enseigne, None);
        assert_eq!(lire(r#"{"depot": "quelquun/ecran-cnc"}"#).depot.as_deref(), Some("quelquun/ecran-cnc"));
        assert_eq!(lire(r#"{"depot": "https://exemple.org/x"}"#).depot, None);
        // ces clés ne sont pas réécrites par l'écran, mais elles ne se perdent pas
        let mut a = lire(r#"{"machine": {"cale": 3}, "enseigne": ["A", "b"], "depot": "x/y"}"#);
        a.veille = 2;
        a.ecrire_dans(&p).unwrap();
        let b = Parametres::lire_de(&p);
        assert!(b.machine.cale == 3.0 && b.enseigne == Some(["A".into(), "b".into()]) && b.veille == 2);
        assert_eq!(b.depot.as_deref(), Some("x/y"));
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn rien_ne_se_perd() {
        let d = std::env::temp_dir().join(format!("ecran-cnc-parametres-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let p = d.join("sous/parametres.json");
        // sans fichier : les valeurs par défaut
        let mut a = Parametres::lire_de(&p);
        assert!(a.veille == 10 && a.anime && a.maj_auto && a.gsender.is_none() && a.dossiers.is_empty());
        a.veille = 30;
        a.ecrire_dans(&p).unwrap();
        assert_eq!(Parametres::lire_de(&p).veille, 30);
        // les réglages écrits à la main, même inconnus de cette version, survivent à un changement fait à l'écran
        std::fs::write(&p, r#"{"contact": "Marcel", "camera": "http://pi:8889/cam", "futur": {"a": 1}, "veille": 2}"#)
            .unwrap();
        let mut a = Parametres::lire_de(&p);
        a.anime = false;
        a.ecrire_dans(&p).unwrap();
        let b = Parametres::lire_de(&p);
        assert!(b == a && b.contact.as_deref() == Some("Marcel") && b.veille == 2 && !b.anime);
        assert!(std::fs::read_to_string(&p).unwrap().contains("\"futur\""));
        // un fichier abîmé n'est pas écrasé : il est mis de côté
        std::fs::write(&p, "{ \"contact\": \"Marcel\",").unwrap();
        let mut a = Parametres::lire_de(&p);
        a.veille = 0;
        a.ecrire_dans(&p).unwrap();
        assert!(std::fs::read_to_string(p.with_extension("json.illisible")).unwrap().contains("Marcel"));
        assert_eq!(Parametres::lire_de(&p).veille, 0);
        std::fs::remove_dir_all(&d).unwrap();
    }
}
