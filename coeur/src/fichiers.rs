//! Les fichiers G-code du dossier personnel du Pi. Lecture seulement : rien n'est jamais modifié ni effacé.

use crate::gcode::{self, Fichier};
use std::collections::{HashSet, VecDeque};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

/// Les extensions que gSender propose, plus « .ngc ».
const EXTENSIONS: [&str; 6] = ["nc", "gcode", "gc", "tap", "cnc", "ngc"];
const TAILLE_MAX: u64 = 60 << 20;
const PROFONDEUR: usize = 5;
/// Pour ne pas fouiller sans fin un dossier immense.
const VISITES_MAX: usize = 20_000;

#[derive(Clone, PartialEq, Debug)]
pub struct Entree {
    pub chemin: PathBuf,
    pub nom: String,
    /// Dossier, vu depuis le dossier fouillé. Vide à la racine.
    pub dossier: String,
    pub date: SystemTime,
    pub taille: u64,
}

/// Du plus récent au plus ancien.
pub fn lister(racines: &[PathBuf]) -> Vec<Entree> {
    let (mut vus, mut r, mut n) = (HashSet::new(), Vec::new(), 0);
    let mut pile: VecDeque<(PathBuf, &Path, usize)> = racines.iter().map(|d| (d.clone(), d.as_path(), 0)).collect();
    while let Some((d, racine, niveau)) = pile.pop_front() {
        // un même dossier atteint par deux chemins (raccourci) ne compte qu'une fois
        if !d.canonicalize().is_ok_and(|c| vus.insert(c)) {
            continue;
        }
        for x in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            n += 1;
            let nom = x.file_name().to_string_lossy().into_owned();
            let chemin = x.path();
            if n > VISITES_MAX || nom.starts_with('.') {
                continue;
            }
            let Ok(m) = std::fs::metadata(&chemin) else { continue };
            if m.is_dir() {
                if niveau < PROFONDEUR && nom != "node_modules" {
                    pile.push_back((chemin, racine, niveau + 1));
                }
            } else if m.is_file()
                && (1..=TAILLE_MAX).contains(&m.len())
                && chemin.extension().is_some_and(|e| EXTENSIONS.iter().any(|x| e.eq_ignore_ascii_case(x)))
            {
                let dossier = d.strip_prefix(racine).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
                r.push(Entree {
                    chemin,
                    nom,
                    dossier,
                    date: m.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                    taille: m.len(),
                });
            }
        }
    }
    r.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| a.chemin.cmp(&b.chemin)));
    r
}

/// Un fichier choisi, lu et prêt à montrer. On charge exactement ce qui a été montré.
pub struct Apercu {
    pub entree: Entree,
    pub octets: Arc<Vec<u8>>,
    pub contenu: Arc<Fichier>,
    pub empreinte: u64,
}
pub fn lire(entree: &Entree) -> Result<Apercu, String> {
    let mut octets = Vec::new();
    std::fs::File::open(&entree.chemin)
        .and_then(|f| f.take(TAILLE_MAX + 1).read_to_end(&mut octets))
        .map_err(|_| "Ce fichier ne se lit pas.")?;
    if octets.is_empty() || octets.len() as u64 > TAILLE_MAX {
        return Err("Ce fichier est vide ou trop gros.".into());
    }
    let texte = latin1(&octets);
    let contenu = gcode::lire(&texte);
    if contenu.trajet.is_empty() {
        return Err("Aucun déplacement trouvé dans ce fichier.".into());
    }
    Ok(Apercu {
        entree: entree.clone(),
        empreinte: gcode::empreinte(&texte),
        octets: Arc::new(octets),
        contenu: Arc::new(contenu),
    })
}
/// Comme gSender lit les fichiers reçus : un octet, un caractère.
pub fn latin1(o: &[u8]) -> String {
    o.iter().map(|&b| b as char).collect()
}

type Choix = Option<(PathBuf, Option<Result<Arc<Apercu>, String>>)>;
/// La liste et l'aperçu, préparés à part pour ne jamais figer l'écran.
#[derive(Clone, Default)]
pub struct Explorateur {
    liste: Arc<Mutex<Option<Vec<Entree>>>>,
    choix: Arc<Mutex<Choix>>,
    cherche: Arc<Mutex<Option<Instant>>>,
}
impl Explorateur {
    /// Un fichier exporté pendant que la page est ouverte apparaît tout seul.
    pub fn suivre(&self, racines: Vec<PathBuf>, reveil: &crate::Reveil) {
        let mut c = self.cherche.lock().unwrap();
        reveil.dans(Duration::from_secs(5));
        if c.is_some_and(|t| t.elapsed() < Duration::from_secs(5)) {
            return;
        }
        *c = Some(Instant::now());
        let (l, reveil) = (self.liste.clone(), reveil.clone());
        std::thread::spawn(move || {
            let r = lister(&racines);
            *l.lock().unwrap() = Some(r);
            reveil.maintenant();
        });
    }
    pub fn liste(&self) -> Option<Vec<Entree>> {
        self.liste.lock().unwrap().clone()
    }
    pub fn choisir(&self, e: &Entree, reveil: &crate::Reveil) {
        *self.choix.lock().unwrap() = Some((e.chemin.clone(), None));
        let (c, e, reveil) = (self.choix.clone(), e.clone(), reveil.clone());
        std::thread::spawn(move || {
            let r = lire(&e).map(Arc::new);
            let mut c = c.lock().unwrap();
            // un autre fichier a pu être touché entre-temps
            if let Some((p, a)) = &mut *c {
                if *p == e.chemin {
                    *a = Some(r);
                }
            }
            reveil.maintenant();
        });
    }
    pub fn choix(&self) -> Choix {
        self.choix.lock().unwrap().clone()
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn liste_et_lecture() {
        let d = std::env::temp_dir().join(format!("ecran-cnc-fichiers-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("gcode/Pièces")).unwrap();
        std::fs::create_dir_all(d.join(".cache")).unwrap();
        let ecrire = |n: &str, t: &[u8], age: u64| {
            std::fs::write(d.join(n), t).unwrap();
            std::fs::File::options()
                .write(true)
                .open(d.join(n))
                .unwrap()
                .set_modified(SystemTime::now() - Duration::from_secs(age))
                .unwrap();
        };
        ecrire("gcode/Pièces/vieux.NC", b"G0 X0 Y0 Z5\nG1 Z-1\nG1 X9", 900);
        ecrire("neuf.gcode", b"(pi\xE8ce)\nG0 X0 Y0 Z5\nG1 Z-2\nG1 X9", 5);
        ecrire("vide.nc", b"", 1);
        ecrire("notes.txt", b"G0 X1", 1);
        ecrire(".cache/cache.nc", b"G0 X1", 1);
        #[cfg(unix)]
        std::os::unix::fs::symlink(&d, d.join("gcode/boucle")).unwrap();
        let l = lister(&[d.clone(), d.join("gcode")]);
        assert_eq!(
            l.iter().map(|e| (e.nom.as_str(), e.dossier.as_str())).collect::<Vec<_>>(),
            [("neuf.gcode", ""), ("vieux.NC", "Pièces")]
        );
        let a = lire(&l[0]).unwrap();
        assert_eq!(a.contenu.zmin, Some(-2.0));
        assert_eq!(a.octets[3], 0xE8);
        std::fs::write(d.join("neuf.gcode"), "bonjour").unwrap();
        assert!(lire(&l[0]).is_err());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
