//! Mises à jour depuis les « Releases » GitHub.
//! Chaque version va dans son dossier ; le lien `actuel` désigne celle qui tourne. Le script de
//! lancement revient à la précédente si la nouvelle ne démarre pas (voir installation/lancer.sh).

use serde_json::Value;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const DEPOT: &str = "Arthuros120/ecran-cnc";
static AUTRE_DEPOT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
/// Pour une version dérivée : chercher les mises à jour dans un autre dépôt GitHub (« propriétaire/dépôt »).
pub fn choisir_depot(d: String) {
    let _ = AUTRE_DEPOT.set(d);
}
/// Code de sortie lu par lancer.sh : redémarrer sur la nouvelle version.
pub const REDEMARRER: i32 = 42;

#[derive(Clone, PartialEq, Debug)]
pub enum Suivi {
    Inconnu,
    Cherche,
    AJour,
    Disponible { version: String, url: String, sha256: String },
    Installe,
    Prete(String),
    Echec(String),
}

#[derive(Clone)]
pub struct Maj {
    pub suivi: Arc<Mutex<Suivi>>,
    reveil: crate::Reveil,
}

fn api() -> String {
    // Adresse de remplacement pour les essais seulement
    #[cfg(feature = "essai")]
    if let Ok(a) = std::env::var("MAJ_API") {
        return a;
    }
    format!("https://api.github.com/repos/{}/releases/latest", AUTRE_DEPOT.get().map_or(DEPOT, String::as_str))
}
fn cible() -> String {
    format!("ecran-cnc-{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}
/// Le dossier d'installation, si ce programme a été lancé depuis versions/<x>/ecran-cnc.
fn racine() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
    let versions = exe.parent()?.parent()?;
    (versions.file_name()? == "versions").then(|| versions.parent().unwrap().into())
}
fn numero(v: &str) -> Option<[u32; 3]> {
    let mut p = v.trim_start_matches('v').split('.').map(|x| x.parse().ok());
    let r = [p.next()??, p.next()??, p.next()??];
    p.next().is_none().then_some(r)
}

impl Maj {
    pub fn new(reveil: crate::Reveil) -> Self {
        Maj { suivi: Arc::new(Mutex::new(Suivi::Inconnu)), reveil }
    }
    pub fn suivi(&self) -> Suivi {
        self.suivi.lock().unwrap().clone()
    }
    fn mettre(&self, s: Suivi) {
        *self.suivi.lock().unwrap() = s;
        self.reveil.maintenant();
    }
    pub fn chercher(&self) {
        if matches!(self.suivi(), Suivi::Cherche | Suivi::Installe | Suivi::Prete(_)) {
            return;
        }
        self.mettre(Suivi::Cherche);
        let m = self.clone();
        std::thread::spawn(move || m.mettre(derniere().unwrap_or_else(|e| Suivi::Echec(e.into()))));
    }
    /// Télécharge, contrôle et prépare la version trouvée. Elle ne tourne qu'au prochain lancement.
    pub fn installer(&self) {
        let Suivi::Disponible { version, url, sha256 } = self.suivi() else { return };
        self.mettre(Suivi::Installe);
        let m = self.clone();
        std::thread::spawn(move || {
            let r = racine()
                .ok_or("Cette copie n’a pas été installée : mise à jour impossible.")
                .and_then(|r| installer(&r, &version, &url, &sha256));
            m.mettre(match r {
                Ok(()) => Suivi::Prete(version),
                Err(e) => Suivi::Echec(e.into()),
            });
        });
    }
}

fn agent(secondes: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(secondes)))
        .user_agent("ecran-cnc")
        .build()
        .new_agent()
}

fn derniere() -> Result<Suivi, &'static str> {
    let mut r = match agent(20).get(api()).header("Accept", "application/vnd.github+json").call() {
        Err(ureq::Error::StatusCode(404)) => return Ok(Suivi::AJour), // aucune version publiée
        r => r.map_err(|_| "Pas de réponse de GitHub.")?,
    };
    let v: Value = r
        .body_mut()
        .read_to_string()
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .ok_or("Réponse de GitHub illisible.")?;
    let s = choisir(&v, VERSION, &cible())?;
    // déjà essayée ici et revenue en arrière : attendre la suivante
    let refusee = racine().and_then(|r| std::fs::read_to_string(r.join("refusee")).ok());
    match &s {
        Suivi::Disponible { version, .. } if refusee.as_deref().map(str::trim) == Some(version) => {
            Err("La dernière version ne marche pas ici, l’ancienne est gardée.")
        }
        _ => Ok(s),
    }
}
fn choisir(v: &Value, ici: &str, cible: &str) -> Result<Suivi, &'static str> {
    let version = v["tag_name"].as_str().unwrap_or("").trim_start_matches('v').to_string();
    let neuve = numero(&version).ok_or("Numéro de version illisible.")?;
    if Some(neuve) <= numero(ici) {
        return Ok(Suivi::AJour);
    }
    let a = v["assets"]
        .as_array()
        .and_then(|l| l.iter().find(|a| a["name"] == cible))
        .ok_or("Pas de version pour cette machine.")?;
    let sha256 = a["digest"]
        .as_str()
        .and_then(|d| d.strip_prefix("sha256:"))
        .filter(|d| d.len() == 64)
        .ok_or("Empreinte absente.")?;
    let url = a["browser_download_url"].as_str().ok_or("Fichier absent.")?;
    Ok(Suivi::Disponible { version, url: url.into(), sha256: sha256.to_lowercase() })
}

fn installer(racine: &Path, version: &str, url: &str, sha256: &str) -> Result<(), &'static str> {
    let ecriture = |_| "Écriture impossible sur la carte SD.";
    let mut octets = Vec::new();
    agent(600)
        .get(url)
        .call()
        .map_err(|_| "Téléchargement interrompu.")?
        .body_mut()
        .as_reader()
        .take(80 << 20)
        .read_to_end(&mut octets)
        .map_err(|_| "Téléchargement interrompu.")?;
    let empreinte: String = Sha256::digest(&octets).iter().map(|b| format!("{b:02x}")).collect();
    if empreinte != sha256 {
        return Err("Fichier abîmé : rien n’a été changé.");
    }
    let d = racine.join("versions").join(version);
    std::fs::create_dir_all(&d).map_err(ecriture)?;
    let (tmp, exe) = (d.join("ecran-cnc.tmp"), d.join("ecran-cnc"));
    std::fs::write(&tmp, &octets).map_err(ecriture)?;
    #[cfg(unix)]
    std::fs::set_permissions(&tmp, std::os::unix::fs::PermissionsExt::from_mode(0o755)).map_err(ecriture)?;
    std::fs::File::open(&tmp).and_then(|f| f.sync_all()).map_err(ecriture)?;
    std::fs::rename(&tmp, &exe).map_err(ecriture)?;
    // la nouvelle version doit au moins s'exécuter ici et donner son numéro
    let dit = std::process::Command::new(&exe)
        .arg("--version")
        .output()
        .map_err(|_| "La nouvelle version ne démarre pas.")?;
    if String::from_utf8_lossy(&dit.stdout).trim() != version {
        return Err("La nouvelle version ne démarre pas.");
    }
    basculer(racine, version).map_err(ecriture)
}

/// `precedent` garde la version qui marche ; `essai` dit à lancer.sh de surveiller la nouvelle.
#[cfg(unix)]
fn basculer(racine: &Path, version: &str) -> std::io::Result<()> {
    let poser = |nom: &str, vers: &Path| {
        let tmp = racine.join(format!("{nom}.tmp"));
        let _ = std::fs::remove_file(&tmp);
        std::os::unix::fs::symlink(vers, &tmp)?;
        std::fs::rename(tmp, racine.join(nom))
    };
    poser("precedent", &std::fs::read_link(racine.join("actuel"))?)?;
    std::fs::write(racine.join("essai"), version)?;
    poser("actuel", &Path::new("versions").join(version))
}
#[cfg(not(unix))]
fn basculer(_: &Path, _: &str) -> std::io::Result<()> {
    Err(std::io::ErrorKind::Unsupported.into())
}

/// Appelé quand l'écran est affiché depuis un moment : la version en essai est bonne.
pub fn confirmer() {
    if let Some(r) = racine() {
        let _ = std::fs::remove_file(r.join("essai"));
        ranger(&r);
    }
}

/// Ne garde que la version en service et la précédente, qui sert au retour en arrière.
fn ranger(racine: &Path) {
    let gardees: Vec<_> = ["actuel", "precedent"].iter().filter_map(|n| racine.join(n).canonicalize().ok()).collect();
    let (true, Ok(l)) = (racine.join("actuel").exists(), std::fs::read_dir(racine.join("versions"))) else { return };
    for v in l.flatten() {
        let numero_seul = v.file_name().to_str().is_some_and(|n| numero(n).is_some());
        // jamais à travers un lien, jamais autre chose qu'un dossier de version
        if numero_seul
            && v.file_type().is_ok_and(|t| t.is_dir())
            && v.path().canonicalize().is_ok_and(|c| !gardees.contains(&c))
        {
            let _ = std::fs::remove_dir_all(v.path());
        }
    }
}

/// Remplace l'écran par le petit bouton du bureau, sans que lancer.sh le croie arrêté. Ne revient qu'en cas d'échec.
pub fn quitter() {
    remplacer("--bouton");
}
/// Rouvre l'écran, par lancer.sh s'il est là : il prend alors la dernière version installée.
pub fn rouvrir() {
    if racine().is_some() {
        std::process::exit(REDEMARRER);
    }
    remplacer("--kiosque");
}
fn remplacer(option: &str) {
    #[cfg(unix)]
    if let Ok(moi) = std::env::current_exe() {
        use std::os::unix::process::CommandExt;
        let e = std::process::Command::new(moi).arg(option).args(std::env::args().filter(|a| a == "--demo")).exec();
        eprintln!("Impossible de changer de fenêtre : {e}");
    }
    #[cfg(not(unix))]
    let _ = option;
}

#[cfg(test)]
mod essais {
    use super::*;
    use serde_json::json;
    #[test]
    fn choix() {
        let h = "a".repeat(64);
        let v = json!({"tag_name":"v2.1.0","assets":[{"name":"ecran-cnc-linux-aarch64","digest":format!("sha256:{h}"),"browser_download_url":"https://x/y"}]});
        assert!(matches!(choisir(&v, "2.0.9", "ecran-cnc-linux-aarch64"), Ok(Suivi::Disponible { .. })));
        assert_eq!(choisir(&v, "2.1.0", "ecran-cnc-linux-aarch64"), Ok(Suivi::AJour));
        assert_eq!(choisir(&v, "10.0.0", "ecran-cnc-linux-aarch64"), Ok(Suivi::AJour));
        assert!(choisir(&v, "2.0.0", "ecran-cnc-linux-arm").is_err());
        assert!(choisir(
            &json!({"tag_name":"v3.0.0","assets":[{"name":"c","browser_download_url":"u"}]}),
            "2.0.0",
            "c"
        )
        .is_err());
        assert_eq!(numero("v1.2"), None);
    }
    #[test]
    #[cfg(unix)]
    fn rangement() {
        let d = std::env::temp_dir().join(format!("ecran-cnc-ranger-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for v in ["2.0.0", "2.0.1", "2.0.2", "notes"] {
            std::fs::create_dir_all(d.join("versions").join(v)).unwrap();
        }
        let reste = || {
            let mut l: Vec<_> = std::fs::read_dir(d.join("versions"))
                .unwrap()
                .map(|x| x.unwrap().file_name().into_string().unwrap())
                .collect();
            l.sort();
            l
        };
        // sans version en service, on ne touche à rien
        ranger(&d);
        assert_eq!(reste().len(), 4);
        std::os::unix::fs::symlink("versions/2.0.2", d.join("actuel")).unwrap();
        std::os::unix::fs::symlink("versions/2.0.1", d.join("precedent")).unwrap();
        ranger(&d);
        assert_eq!(reste(), ["2.0.1", "2.0.2", "notes"]);
        std::fs::remove_dir_all(&d).unwrap();
    }
}
