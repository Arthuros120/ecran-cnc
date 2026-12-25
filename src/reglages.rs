//! Paramètres de l'écran (pas ceux de la CNC), gardés dans ~/.config/ecran-cnc/parametres.json.

use serde_json::{json, Value};
use std::path::PathBuf;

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
}

pub fn maison() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
}
pub fn chemin() -> PathBuf {
    std::env::var_os("PARAMETRES_ECRAN_CNC").map(PathBuf::from).unwrap_or_else(|| maison().join(".config/ecran-cnc/parametres.json"))
}

impl Parametres {
    pub fn lire() -> Self {
        let v: Value = std::fs::read_to_string(chemin()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let t = |c: &str| v[c].as_str().filter(|s| !s.is_empty()).map(String::from);
        let b = |c: &str| v[c].as_bool().unwrap_or(true);
        Parametres { veille: v["veille"].as_u64().unwrap_or(10) as u32, veille_3d: b("veille_3d"), anime: b("anime"), maj_auto: b("maj_auto"), gsender: t("gsender"), camera: t("camera"), contact: t("contact"), dossiers: v["dossiers"].as_array().into_iter().flatten().filter_map(|d| d.as_str().map(PathBuf::from)).collect() }
    }
    pub fn dossiers_gcode(&self) -> Vec<PathBuf> {
        if self.dossiers.is_empty() { vec![maison()] } else { self.dossiers.clone() }
    }
    pub fn ecrire(&self) -> std::io::Result<()> {
        let p = chemin();
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d)?;
        }
        let v = json!({"veille": self.veille, "veille_3d": self.veille_3d, "anime": self.anime, "maj_auto": self.maj_auto, "gsender": self.gsender, "camera": self.camera, "contact": self.contact, "dossiers": self.dossiers});
        let tmp = p.with_extension("tmp");
        std::fs::write(&tmp, format!("{v:#}\n"))?;
        std::fs::rename(tmp, p)
    }
}
