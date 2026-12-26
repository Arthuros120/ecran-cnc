//! Paramètres de l'écran (pas ceux de la CNC), gardés dans ~/.config/ecran-cnc/parametres.json.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[derive(Clone, PartialEq)]
pub struct Parametres {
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
        Parametres {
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
        std::fs::write(&p, r#"{"contact": "Arthur", "camera": "http://pi:8889/cam", "futur": {"a": 1}, "veille": 2}"#)
            .unwrap();
        let mut a = Parametres::lire_de(&p);
        a.anime = false;
        a.ecrire_dans(&p).unwrap();
        let b = Parametres::lire_de(&p);
        assert!(b == a && b.contact.as_deref() == Some("Arthur") && b.veille == 2 && !b.anime);
        assert!(std::fs::read_to_string(&p).unwrap().contains("\"futur\""));
        // un fichier abîmé n'est pas écrasé : il est mis de côté
        std::fs::write(&p, "{ \"contact\": \"Arthur\",").unwrap();
        let mut a = Parametres::lire_de(&p);
        a.veille = 0;
        a.ecrire_dans(&p).unwrap();
        assert!(std::fs::read_to_string(p.with_extension("json.illisible")).unwrap().contains("Arthur"));
        assert_eq!(Parametres::lire_de(&p).veille, 0);
        std::fs::remove_dir_all(&d).unwrap();
    }
}
