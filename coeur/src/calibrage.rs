//! Mesurer la course d'un axe ($130, $131, $132), avec le capteur de fin de course ou à l'œil.
//!
//! Aller au-delà de la limite actuelle demande de l'agrandir un moment. Les valeurs d'origine sont d'abord
//! écrites dans un fichier : si l'écran, gSender ou le Pi s'arrête en route, elles sont remises à la reprise.
//! Les butées logicielles ($20) restent actives, avec une limite à peine agrandie : jamais de course libre.

use crate::etat::{fr, Etat, Machine, Reglages};
use crate::gsender::Liaison;
use serde_json::json;
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

pub const AXES: [&str; 3] = ["X", "Y", "Z"];
/// Distance gardée entre la limite et le bout mesuré, en mm.
pub const MARGE: f64 = 2.0;
/// De combien on peut dépasser la limite actuelle pendant la mesure, en mm.
const PLUS: f64 = 15.0;
/// À cette distance de la limite actuelle, on n'avance plus que d'un mm à la fois.
const DOUCEMENT: f64 = 10.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Etape {
    /// On appuie sur le capteur avec le doigt, machine immobile.
    Essai,
    /// Dernières vérifications avant de bouger.
    Pret,
    /// L'axe avance tout seul jusqu'au capteur.
    Mesure,
    /// L'utilisateur fait avancer l'axe et dit quand il est au bout.
    Oeil,
    /// L'axe recule, les réglages sont remis, puis la machine refait son Home.
    Retour,
    Resultat,
}

#[derive(Clone, Debug)]
pub struct Calibrage {
    pub axe: usize,
    pub etape: Etape,
    pub a_l_oeil: bool,
    /// Limite actuelle, en mm.
    pub ancien: f64,
    /// Sens de la machine en s'éloignant du Home.
    sens: f64,
    /// 0 : rien, 1 : vu relâché, 2 : vu appuyé, 3 : relâché après l'appui.
    pub capteur: u8,
    pub verifie: bool,
    /// « C'est le bout », dit par l'utilisateur.
    pub au_bout: bool,
    pub mesure: f64,
    pub nouveau: f64,
}

impl Calibrage {
    pub fn cle(&self) -> u32 {
        130 + self.axe as u32
    }
    /// Le plus grand réglage permis : toujours un peu avant le bout mesuré.
    pub fn maximum(&self) -> f64 {
        self.mesure - 1.0
    }
    pub fn ajuster(&mut self, d: f64) {
        self.nouveau = (self.nouveau + d).clamp(10.0_f64.min(self.maximum()), self.maximum());
    }
}

fn nombre(r: &Reglages, k: u32) -> Option<f64> {
    r.get(&k)?.trim().parse().ok()
}
/// Vrai si la carte a bien ces valeurs.
fn conformes(r: &Option<Reglages>, voulu: &[(u32, String)]) -> bool {
    r.as_ref().is_some_and(|r| {
        voulu
            .iter()
            .all(|(k, v)| matches!((nombre(r, *k), v.trim().parse::<f64>()), (Some(a), Ok(b)) if (a - b).abs() < 0.002))
    })
}
/// Sens de l'axe en partant du Home, d'après $23. Rien si le Home n'est pas la position 0.
pub fn sens(e: &Etat, axe: usize) -> Option<f64> {
    let masque = nombre(e.reglages.as_ref()?, 23)? as u32;
    let s = if masque >> axe & 1 == 1 { 1.0 } else { -1.0 };
    // une position du mauvais côté de 0 : cette carte compte autrement
    (e.mpos[axe] * s > -0.5).then_some(s)
}
/// Où l'axe a vraiment touché. La carte le dit après sa remise à zéro ; si sa réponse est hors du
/// dernier pas, on garde le début de ce pas : la limite sera plus courte, jamais plus longue.
fn point_de_contact(lu: f64, avant: f64, but: f64) -> f64 {
    if (avant - 0.3..=but + 0.3).contains(&lu) {
        lu
    } else {
        avant
    }
}
fn limite(mesure: f64, marge: f64) -> f64 {
    ((mesure - marge) * 2.0).floor() / 2.0
}

fn fichier() -> PathBuf {
    crate::reglages::chemin().with_file_name("calibrage-en-cours.json")
}
fn garder(v: &[(u32, String)]) -> std::io::Result<()> {
    use std::io::Write;
    let p = fichier();
    if p.exists() {
        // une mesure interrompue n'a pas encore été remise : ses valeurs sont les bonnes
        return Ok(());
    }
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = p.with_extension("tmp");
    let mut f = std::fs::File::create(&tmp)?;
    write!(f, "{}", json!(v))?;
    f.sync_all()?;
    std::fs::rename(&tmp, &p)?;
    std::fs::File::open(p.parent().unwrap_or(&p))?.sync_all()
}
fn gardes() -> Option<Vec<(u32, String)>> {
    serde_json::from_str(&std::fs::read_to_string(fichier()).ok()?).ok()
}
/// Une mesure interrompue attend que ses réglages soient remis.
pub fn a_remettre() -> bool {
    fichier().exists()
}

type Suite<T> = Result<T, &'static str>;
const ARRETEE: &str = "Mesure arrêtée. Les réglages d’avant sont remis.";
const EN_ALARME: &str = "La CNC est en alarme. Mesure annulée.";
const MUETTE: &str = "La CNC n’a pas accepté le réglage. Rien n’est changé.";

impl Liaison {
    /// Ouvre la mesure d'un axe. Avec le capteur, on l'essaie d'abord au doigt.
    pub fn calibrer(&self, axe: usize, a_l_oeil: bool) {
        let mut e = self.etat();
        if !e.libre() || !e.home || e.calibrage.is_some() {
            return;
        }
        if a_remettre() {
            return e.dire("Une mesure interrompue est en train d’être annulée. Réessayez dans un instant.");
        }
        let (Some(ancien), Some(sens)) = (e.reglages.as_ref().and_then(|r| nombre(r, 130 + axe as u32)), sens(&e, axe))
        else {
            return e.dire("Cet axe ne peut pas être mesuré depuis l’écran.");
        };
        e.avis = None;
        let etape = if a_l_oeil { Etape::Pret } else { Etape::Essai };
        // gSender ne redit rien tant que rien ne change : on part de l’état connu
        let capteur = !e.capteurs[axe] as u8;
        e.calibrage = Some(Calibrage {
            axe,
            etape,
            a_l_oeil,
            ancien,
            sens,
            capteur,
            verifie: false,
            au_bout: false,
            mesure: 0.0,
            nouveau: 0.0,
        });
        drop(e);
        if a_l_oeil {
            return;
        }
        // machine immobile : les capteurs sont seulement lus. Sinon, y toucher mettrait la CNC en alarme.
        self.a_part(move |l| {
            let fini = l.regler_un_moment(axe, false).and_then(|()| {
                l.attendre(180_000, |e| e.calibrage.as_ref().is_none_or(|c| c.capteur == 3));
                if l.etat().calibrage.is_none() {
                    Err("")
                } else {
                    l.remettre()
                }
            });
            l.conclure(fini, Etape::Essai, Etape::Pret);
        });
    }

    /// Fait avancer l'axe jusqu'au bout, recule, remet les réglages et refait le Home.
    pub fn mesurer(&self) {
        let mut e = self.etat();
        let Some(c) = e.calibrage.clone().filter(|c| c.etape == Etape::Pret && c.verifie) else { return };
        if !e.libre() || !e.home {
            return;
        }
        (e.trajet, e.contour) = (true, false);
        e.calibrage.as_mut().unwrap().etape = Etape::Mesure;
        drop(e);
        self.a_part(move |l| {
            let r = l.aller_au_bout(&c);
            l.etat().trajet = false;
            l.conclure(r, Etape::Retour, Etape::Resultat);
        });
    }

    fn conclure(&self, r: Suite<()>, de: Etape, vers: Etape) {
        let mut e = self.etat();
        match r {
            Ok(()) => {
                if let Some(c) = e.calibrage.as_mut().filter(|c| c.etape == de) {
                    c.etape = vers;
                }
            }
            Err(m) => {
                e.calibrage = None;
                if !m.is_empty() {
                    e.dire(m);
                }
            }
        }
    }

    /// Agrandit un peu la limite de l'axe. Les capteurs restent actifs, sauf pour l'essai au doigt.
    fn regler_un_moment(&self, axe: usize, bouger: bool) -> Suite<()> {
        let r = self.etat().reglages.clone().ok_or(MUETTE)?;
        let cle = 130 + axe as u32;
        let lire = |k: u32| r.get(&k).cloned().ok_or(MUETTE);
        let voulu = if bouger {
            vec![(20, "1".into()), (21, "1".into()), (cle, format!("{:.3}", nombre(&r, cle).ok_or(MUETTE)? + PLUS))]
        } else {
            vec![(21, "0".into())]
        };
        let avant = voulu.iter().map(|(k, _): &(u32, String)| Ok((*k, lire(*k)?))).collect::<Suite<Vec<_>>>()?;
        garder(&avant).map_err(|_| "Impossible de garder une copie des réglages. Rien n’est changé.")?;
        self.ecrire_reglages(&voulu)
    }
    /// Écrit, relit, et ne rend « bon » que si la carte a les valeurs voulues.
    fn ecrire_reglages(&self, v: &[(u32, String)]) -> Suite<()> {
        for _ in 0..2 {
            for (k, x) in v {
                self.cmd(json!(["gcode", format!("${k}={x}")]));
            }
            thread::sleep(Duration::from_millis(300));
            self.cmd(json!(["gcode", "$$"]));
            if self.attendre(4000, |e| conformes(&e.reglages, v)) {
                return Ok(());
            }
        }
        Err(MUETTE)
    }
    fn remettre(&self) -> Suite<()> {
        let Some(v) = gardes() else { return Ok(()) };
        self.ecrire_reglages(&v)?;
        std::fs::remove_file(fichier()).map_err(|_| "Les réglages sont remis, mais leur copie n’a pas pu être effacée.")
    }
    /// Après un arrêt en route : remet les réglages d'origine dès que la CNC est au repos.
    pub fn reprendre_calibrage(&self) {
        if !a_remettre() {
            return;
        }
        let repos = |e: &Etat| {
            e.calibrage.is_none()
                && !e.trajet
                && !e.usine()
                && e.port.is_some()
                && matches!(e.mach, Machine::Idle | Machine::Alarm)
        };
        if !repos(&self.etat()) {
            return;
        }
        thread::sleep(Duration::from_millis(500));
        if repos(&self.etat()) && self.remettre().is_ok() {
            self.etat().dire(ARRETEE);
        }
    }

    fn aller_au_bout(&self, c: &Calibrage) -> Suite<()> {
        let (i, nom) = (c.axe, AXES[c.axe]);
        let place = |e: &Etat| e.mpos[i] * c.sens;
        let continuer = || if self.etat().trajet { Ok(()) } else { Err(ARRETEE) };
        self.regler_un_moment(i, true)?;
        continuer()?;
        self.cmd(json!(["gcode", "M5"]));
        self.cmd(json!(["gcode", "$J=G21G90G53Z-1F1000"]));
        let haut = self.arrivee(90_000, |e| e.alarme.is_some() || (e.mach == Machine::Idle && e.mpos[2] > -1.2));
        continuer()?;
        if self.etat().alarme.is_some() {
            return Err(EN_ALARME);
        }
        if !haut {
            return Err("La fraise n’est pas arrivée en haut. Mesure annulée.");
        }
        let aller = |but: f64, f: u32| self.cmd(json!(["gcode", format!("$J=G21G90G53{nom}{:.3}F{f}", but * c.sens)]));
        let alarme = |e: &Etat| e.alarme.as_deref() == Some("1");

        // jusqu'ici, la limite actuelle a déjà été vérifiée
        let depart = (c.ancien - DOUCEMENT).max(place(&self.etat()));
        aller(depart, 1000);
        let arrive = self
            .arrivee(120_000, |e| e.alarme.is_some() || (e.mach == Machine::Idle && (place(e) - depart).abs() < 0.1));
        continuer_ou_alarme(&self.etat())?;
        let (mut avant, mut but) = (0.0, depart);
        if !arrive {
            return Err("L’axe n’est pas arrivé près du bout. Mesure annulée.");
        }
        if !alarme(&self.etat()) {
            avant = depart;
            if c.a_l_oeil {
                if let Some(k) = self.etat().calibrage.as_mut() {
                    k.etape = Etape::Oeil;
                }
                // l'utilisateur avance avec les boutons, jusqu'au bout ou jusqu'au capteur
                self.attendre(15 * 60_000, |e| {
                    if e.mach == Machine::Idle {
                        avant = place(e);
                    }
                    but = avant + 1.0;
                    !e.trajet || e.alarme.is_some() || e.calibrage.as_ref().is_none_or(|k| k.au_bout)
                });
                continuer_ou_alarme(&self.etat())?;
                if !alarme(&self.etat()) && !self.etat().calibrage.as_ref().is_some_and(|k| k.au_bout) {
                    return Err(ARRETEE);
                }
            } else {
                loop {
                    but = avant + 1.0;
                    if but > c.ancien + PLUS - 0.5 {
                        return Err("Le capteur n’a pas été touché. Mesurez cet axe à la main.");
                    }
                    aller(but, 200);
                    let ok = self.arrivee(8000, |e| {
                        e.alarme.is_some() || (e.mach == Machine::Idle && (place(e) - but).abs() < 0.05)
                    });
                    continuer_ou_alarme(&self.etat())?;
                    if alarme(&self.etat()) {
                        break;
                    }
                    if !ok {
                        return Err("L’axe s’est arrêté avant le capteur. Mesure annulée.");
                    }
                    avant = but;
                }
            }
        }
        if let Some(k) = self.etat().calibrage.as_mut() {
            k.etape = Etape::Retour;
        }

        // le bout est touché : la carte est bloquée par son capteur, ou l'utilisateur l'a dit
        let bout = if alarme(&self.etat()) {
            self.cmd(json!(["reset"]));
            thread::sleep(Duration::from_millis(1500));
            self.cmd(json!(["statusreport"]));
            // le capteur doit être vu enfoncé, sinon l'alarme venait d'ailleurs
            let vu = self.attendre(2500, |e| e.capteurs[i]);
            let lu = place(&self.etat());
            self.cmd(json!(["unlock"]));
            if !self.attendre(3000, |e| e.mach == Machine::Idle) {
                return Err("La CNC reste bloquée. Éteignez-la et écartez l’axe du capteur à la main.");
            }
            if !vu {
                return Err("La CNC s’est arrêtée, mais pas sur ce capteur. Refaites le Home.");
            }
            self.ecrire_reglages(&[(21, "0".into())])?;
            point_de_contact(lu, avant, but)
        } else {
            place(&self.etat())
        };
        // s'écarter du capteur avant tout Home : un capteur resté enfoncé fausserait le Home
        let recul = bout - 4.0;
        aller(recul, 200);
        let libre = self
            .arrivee(30_000, |e| e.alarme.is_some() || (e.mach == Machine::Idle && (place(e) - recul).abs() < 1.5))
            && self.etat().alarme.is_none()
            && self.attendre(1500, |e| !e.capteurs[i]);
        continuer()?;
        if !libre {
            return Err("L’axe ne s’est pas écarté du capteur. Écartez-le à la main avant de refaire le Home.");
        }
        self.remettre()?;
        {
            let mut e = self.etat();
            let marge = e.mesures.marge_limites;
            let Some(k) = e.calibrage.as_mut() else { return Err(ARRETEE) };
            (k.mesure, k.nouveau, k.verifie) = (bout, limite(bout, marge), false);
            e.home = false;
        }
        self.cmd(json!(["homing"]));
        let debut = Instant::now();
        let ok = self.attendre(120_000, |e| {
            e.home
                || !e.trajet
                || (e.alarme.as_deref().is_some_and(|a| a != "Homing") && debut.elapsed() > Duration::from_secs(3))
        });
        if ok && self.etat().home {
            Ok(())
        } else {
            Err("Le Home n’a pas abouti. Refaites-le, puis recommencez la mesure.")
        }
    }

    /// Un pas à l'œil. Près du bout, jamais plus d'un mm à la fois.
    pub fn avancer_a_l_oeil(&self, pas: f64) {
        let e = self.etat();
        let Some(c) = e.calibrage.clone().filter(|c| c.etape == Etape::Oeil) else { return };
        if e.mach != Machine::Idle {
            return;
        }
        let ici = e.mpos[c.axe] * c.sens;
        let pas = if pas > 0.0 && ici + pas > c.ancien - DOUCEMENT + 0.5 { pas.min(1.0) } else { pas };
        drop(e);
        self.cmd(json!(["gcode", format!("$J=G21G91{}{:.3}F200", AXES[c.axe], pas * c.sens)]));
    }

    /// Enregistre la limite choisie dans la carte, après relecture.
    pub fn enregistrer_limite(&self) {
        let mut e = self.etat();
        let Some(c) = e.calibrage.take().filter(|c| c.etape == Etape::Resultat && c.nouveau <= c.maximum()) else {
            return;
        };
        if !e.libre() {
            e.calibrage = Some(c);
            return e.dire("La machine est occupée.");
        }
        drop(e);
        self.a_part(move |l| {
            let r = l.ecrire_reglages(&[(c.cle(), format!("{:.3}", c.nouveau))]);
            l.etat().dire(match r {
                Ok(()) => format!("Limite {} enregistrée\u{a0}: {} mm.", AXES[c.axe], fr(c.nouveau, 1)),
                Err(m) => m.into(),
            });
        });
    }
    pub fn abandonner_calibrage(&self) {
        let bouge = self.etat().trajet;
        if bouge {
            self.jog_stop();
        }
        // le fil de mesure le voit et s'arrête ; `reprendre_calibrage` remet les réglages
        self.etat().calibrage = None;
    }
}

/// Une alarme 1 est le contact attendu. Une autre, ou Stop, arrête tout.
fn continuer_ou_alarme(e: &Etat) -> Suite<()> {
    match e.alarme.as_deref() {
        Some("1") => Ok(()),
        Some(_) => Err(EN_ALARME),
        None if !e.trajet => Err(ARRETEE),
        None => Ok(()),
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn calculs() {
        assert_eq!(limite(76.0, MARGE), 74.0);
        assert_eq!(limite(74.3, MARGE), 72.0);
        assert_eq!(point_de_contact(75.4, 75.0, 76.0), 75.4);
        // réponse absurde après la remise à zéro : on garde le côté sûr
        assert_eq!(point_de_contact(0.0, 75.0, 76.0), 75.0);
        let mut c = Calibrage {
            axe: 2,
            etape: Etape::Resultat,
            a_l_oeil: false,
            ancien: 72.0,
            sens: -1.0,
            capteur: 3,
            verifie: true,
            au_bout: false,
            mesure: 75.4,
            nouveau: 73.0,
        };
        for _ in 0..9 {
            c.ajuster(0.5);
        }
        assert_eq!((c.nouveau, c.cle()), (74.4, 132));
    }
    #[test]
    fn sens_des_axes() {
        let mut e = Etat { reglages: Some([(23, "1".into())].into()), ..Default::default() };
        assert_eq!([0, 1, 2].map(|i| sens(&e, i)), [Some(1.0), Some(-1.0), Some(-1.0)]);
        e.mpos = [-290.0, 0.0, 0.0];
        assert_eq!(sens(&e, 0), None);
        assert!(
            conformes(&e.reglages, &[(23, "1.000".into())])
                && !conformes(&e.reglages, &[(21, "1".into())])
                && !conformes(&None, &[])
        );
    }
}
