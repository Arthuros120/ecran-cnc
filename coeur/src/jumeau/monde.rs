//! Le monde physique du jumeau : où sont vraiment les axes, les capteurs, la pièce, la fraise, la cale et la pince.
//!
//! La carte simulée ne voit ce monde que par ses broches d'entrée, et ne le change qu'en faisant tourner ses
//! moteurs. Un axe qui tape en butée ou une fraise qui bute sur la pièce n'avance plus : la carte, elle, continue
//! de compter. L'écart entre les deux est exactement ce qu'un Home rattrape sur la vraie machine.
//!
//! Repère : celui de la machine après un Home réussi avec les réglages d'usine. X de 0 (gauche) à 295,
//! Y de -166 (devant) à 0 (au fond), Z de -73 (bas) à 0 (haut), en mm.

use super::grbl::Entrees;

/// Épaisseur de la cale de palpage, en mm.
pub const CALE: f64 = 1.6;
/// Côté d'une case de la pièce, en mm.
const CASE: f64 = 0.5;

/// Un axe : ses butées mécaniques, et ses capteurs (enfoncés au-delà de ces positions).
#[derive(Clone, Copy, Debug)]
pub struct Axe {
    pub butees: [f64; 2],
    pub capteur_bas: f64,
    pub capteur_haut: f64,
}
/// Mesures de la LUNYEE 3018 Pro Ultra de Pascal : courses relevées le 05/12 et le 25/12/2026.
/// Le capteur de Home est à 2 mm du zéro (`$27`), l'autre à 2 mm au-delà de la course réglée.
pub const AXES: [Axe; 3] = [
    Axe { butees: [-3.5, 298.5], capteur_bas: -2.0, capteur_haut: 297.0 },
    Axe { butees: [-169.5, 3.5], capteur_bas: -168.0, capteur_haut: 2.0 },
    Axe { butees: [-76.5, 3.5], capteur_bas: -75.4, capteur_haut: 2.0 },
];
/// Le bout de l'axe où se trouve le capteur de Home : X à gauche, Y au fond, Z en haut.
const HOME_EN_HAUT: [bool; 3] = [false, true, true];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Gravite {
    Info,
    Attention,
    Casse,
}

/// La pièce à usiner : un bloc dont on connaît la hauteur restante en chaque point.
#[derive(Clone)]
pub struct Piece {
    /// Coin avant gauche, dans le repère de la machine.
    pub coin: [f64; 2],
    pub taille: [f64; 3],
    pub nx: usize,
    pub ny: usize,
    pub hauteurs: Vec<f32>,
    /// Change à chaque copeau enlevé.
    pub version: u64,
}
impl Piece {
    pub fn neuve(coin: [f64; 2], taille: [f64; 3]) -> Self {
        let (nx, ny) = ((taille[0] / CASE).round() as usize, (taille[1] / CASE).round() as usize);
        Piece { coin, taille, nx, ny, hauteurs: vec![taille[2] as f32; nx * ny], version: 0 }
    }
    pub fn case(&self) -> f64 {
        CASE
    }
    /// Les cases sous un disque : rangs et centre de chacune.
    fn sous(&self, x: f64, y: f64, rayon: f64) -> impl Iterator<Item = usize> + '_ {
        let (lx, ly) = (x - self.coin[0], y - self.coin[1]);
        let borne = |v: f64, n: usize| ((v / CASE).floor().max(0.0) as usize).min(n);
        let (i0, i1) = (borne(lx - rayon, self.nx), borne(lx + rayon + CASE, self.nx));
        let (j0, j1) = (borne(ly - rayon, self.ny), borne(ly + rayon + CASE, self.ny));
        (j0..j1)
            .flat_map(move |j| (i0..i1).map(move |i| (i, j)))
            .filter(move |&(i, j)| {
                let (cx, cy) = ((i as f64 + 0.5) * CASE - lx, (j as f64 + 0.5) * CASE - ly);
                cx * cx + cy * cy <= rayon * rayon
            })
            .map(move |(i, j)| j * self.nx + i)
    }
    /// Hauteur la plus haute sous le disque. Rien si la fraise n'est pas au-dessus de la pièce.
    pub fn dessus(&self, x: f64, y: f64, rayon: f64) -> Option<f64> {
        self.sous(x, y, rayon).map(|k| self.hauteurs[k] as f64).reduce(f64::max)
    }
    /// Enlève la matière au-dessus de `z` sous le disque. Rend la plus grande épaisseur enlevée.
    fn creuser(&mut self, x: f64, y: f64, rayon: f64, z: f64) -> f64 {
        let cases: Vec<usize> = self.sous(x, y, rayon).collect();
        let mut enleve: f64 = 0.0;
        for k in cases {
            let h = self.hauteurs[k] as f64;
            if h > z {
                enleve = enleve.max(h - z);
                self.hauteurs[k] = z as f32;
            }
        }
        if enleve > 0.0 {
            self.version += 1;
        }
        enleve
    }
    /// Volume enlevé depuis le début, en mm³.
    pub fn copeaux(&self) -> f64 {
        self.hauteurs.iter().map(|h| (self.taille[2] - *h as f64) * CASE * CASE).sum()
    }
}

pub struct Monde {
    /// Interrupteur de la CNC. L'arrêt d'urgence coupe la même alimentation.
    pub interrupteur: bool,
    pub urgence: bool,
    pub usb: bool,
    /// Vraie position des axes.
    pub q: [f64; 3],
    /// Un doigt appuie sur un capteur de l'axe.
    pub doigt: [bool; 3],
    /// Capteurs présents au bout opposé au Home.
    pub capteurs_opposes: bool,
    pub piece: Option<Piece>,
    /// La cale est posée sous la fraise, sur la pièce (ou sur le plateau).
    pub cale: bool,
    pub pince: bool,
    /// La cale est tenue à la main contre la fraise, pour l'essai du contact.
    pub cale_a_la_main: bool,
    /// Hauteur du bout de la fraise au-dessus du plateau quand Z est tout en haut, en mm.
    pub hauteur: f64,
    pub diametre: f64,
    pub fraise_cassee: bool,
    /// Vitesse réelle de la broche, en tr/min.
    pub broche: f64,
    /// Pas perdus depuis la mise sous tension, par axe, en mm : l'erreur de position de la carte.
    pub perdus: [f64; 3],
    pub journal: Vec<(f64, Gravite, String)>,
    pub t: f64,
}

impl Default for Monde {
    fn default() -> Self {
        Monde {
            interrupteur: true,
            urgence: false,
            usb: true,
            q: [118.0, -64.0, -21.0],
            doigt: [false; 3],
            capteurs_opposes: true,
            piece: Some(Piece::neuve([70.0, -140.0], [120.0, 80.0, 12.0])),
            cale: false,
            pince: false,
            cale_a_la_main: false,
            hauteur: 72.0,
            diametre: 3.175,
            fraise_cassee: false,
            broche: 0.0,
            perdus: [0.0; 3],
            journal: vec![],
            t: 0.0,
        }
    }
}

impl Monde {
    pub fn sous_tension(&self) -> bool {
        self.interrupteur && !self.urgence
    }
    pub fn noter(&mut self, g: Gravite, t: impl Into<String>) {
        let t = t.into();
        // le même incident, répété à chaque pas de temps, n'est noté qu'une fois
        if self.journal.iter().rev().take(4).any(|l| l.2 == t && self.t - l.0 < 3.0) {
            return;
        }
        self.journal.push((self.t, g, t));
        if self.journal.len() > 200 {
            self.journal.remove(0);
        }
    }

    /// Ce que la carte lit sur ses broches.
    pub fn entrees(&self) -> Entrees {
        let mut limites = self.doigt;
        for i in 0..3 {
            let a = &AXES[i];
            let (bas, haut) = (self.q[i] <= a.capteur_bas, self.q[i] >= a.capteur_haut);
            let (home, oppose) = if HOME_EN_HAUT[i] { (haut, bas) } else { (bas, haut) };
            limites[i] |= home || (oppose && self.capteurs_opposes);
        }
        Entrees { limites, palpeur: self.contact() }
    }
    /// Hauteur du bout de la fraise au-dessus du plateau.
    pub fn bout(&self) -> f64 {
        self.hauteur + self.q[2]
    }
    /// Hauteur de ce qui se trouve sous la fraise, sans la cale : la pièce, sinon le plateau.
    pub fn sol(&self) -> f64 {
        self.piece.as_ref().and_then(|p| p.dessus(self.q[0], self.q[1], self.diametre / 2.0)).unwrap_or(0.0)
    }
    /// Le circuit du palpeur : il faut la pince sur la fraise, et la cale qui touche la fraise.
    pub fn contact(&self) -> bool {
        self.pince
            && !self.fraise_cassee
            && (self.cale_a_la_main || (self.cale && self.bout() <= self.sol() + CALE + 1e-9))
    }

    /// Pousser un axe à la main, de `d` mm. Rend faux si rien n'a bougé : sous tension, les moteurs tiennent
    /// les axes ; et la fraise ne traverse ni la pièce ni les butées.
    pub fn pousser(&mut self, axe: usize, d: f64) -> bool {
        if self.sous_tension() {
            return false;
        }
        let (avant, b) = (self.q, AXES[axe].butees);
        self.q[axe] = (self.q[axe] + d).clamp(b[0], b[1]);
        let plancher = self.sol() + if self.cale { CALE } else { 0.0 };
        if self.bout() < plancher - 1e-9 {
            if axe == 2 {
                self.q[2] = plancher - self.hauteur;
            } else {
                self.q = avant;
            }
        }
        self.q != avant
    }

    /// Les moteurs ont tourné de `d` mm pendant `dt` secondes ; la broche est commandée à `broche` tr/min.
    pub fn suivre(&mut self, d: [f64; 3], dt: f64, broche: f64) {
        self.t += dt;
        let voulue = if self.sous_tension() { broche } else { 0.0 };
        let pente = 8000.0 * dt;
        self.broche += (voulue - self.broche).clamp(-pente, pente);
        if d == [0.0; 3] {
            return;
        }
        if !self.sous_tension() {
            // moteurs sans courant : la carte compte dans le vide
            for i in 0..3 {
                self.perdus[i] += d[i];
            }
            return;
        }
        let tourne = self.broche > 2000.0;
        let avant = self.q;
        let mut but = [0, 1, 2].map(|i| self.q[i] + d[i]);
        for i in 0..3 {
            let b = AXES[i].butees;
            if but[i] < b[0] || but[i] > b[1] {
                but[i] = but[i].clamp(b[0], b[1]);
                self.noter(
                    Gravite::Casse,
                    format!("L’axe {} a tapé en butée : les moteurs ont sauté des pas.", ['X', 'Y', 'Z'][i]),
                );
            }
        }
        let rayon = self.diametre / 2.0;
        let dessus = |m: &Monde, x: f64, y: f64| m.piece.as_ref().and_then(|p| p.dessus(x, y, rayon));
        // en travers : une fraise à l'arrêt ne traverse pas la matière
        if !self.fraise_cassee && !tourne && (d[0] != 0.0 || d[1] != 0.0) {
            if let Some(h) = dessus(self, but[0], but[1]) {
                if self.bout() < h - 0.05 && dessus(self, avant[0], avant[1]).is_none_or(|a| self.bout() >= a - 0.05) {
                    self.fraise_cassee = true;
                    self.noter(
                        Gravite::Casse,
                        "La fraise a heurté le côté de la pièce, broche arrêtée : fraise cassée.",
                    );
                }
            }
        }
        self.q[0] = but[0];
        self.q[1] = but[1];
        // en descente
        let sol = dessus(self, but[0], but[1]).unwrap_or(0.0);
        let sur_piece = dessus(self, but[0], but[1]).is_some();
        let bout = self.hauteur + but[2];
        let plancher = if self.fraise_cassee {
            f64::MIN
        } else if self.cale {
            // la cale plie un peu, puis l'axe force dessus
            sol + CALE - 0.3
        } else if sur_piece && tourne {
            0.0
        } else {
            sol
        };
        if bout < plancher {
            but[2] = plancher - self.hauteur;
            let quoi = if self.cale {
                "La fraise écrase la cale : le contact n’a pas arrêté la descente."
            } else if sur_piece {
                "La fraise appuie sur la pièce, broche arrêtée."
            } else {
                "La fraise a touché le plateau."
            };
            self.noter(Gravite::Casse, quoi);
        }
        self.q[2] = but[2];
        if self.cale && tourne && self.bout() < sol + CALE + 3.0 {
            self.noter(Gravite::Casse, "La broche tourne au-dessus de la cale de palpage.");
        }
        // la coupe
        if tourne && !self.fraise_cassee && !self.cale {
            let (x, y, z) = (self.q[0], self.q[1], self.bout());
            let allure = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() / dt * 60.0;
            if let Some(p) = self.piece.as_mut() {
                let enleve = p.creuser(x, y, rayon, z.max(0.0));
                if enleve > 0.0 && allure > 1600.0 {
                    self.noter(Gravite::Attention, "Déplacement rapide dans la matière.");
                }
                if enleve > 2.0 * self.diametre {
                    self.noter(Gravite::Attention, format!("Passe très profonde : {enleve:.1} mm d’un coup."));
                }
            }
        }
        for i in 0..3 {
            self.perdus[i] += avant[i] + d[i] - self.q[i];
        }
    }

    /// La carte s'est arrêtée net à pleine vitesse : les moteurs sautent quelques pas.
    pub fn glisser(&mut self, vitesse: f64, sens: [f64; 3]) {
        let saut = (vitesse * 0.012).min(0.4);
        if saut < 0.01 {
            return;
        }
        for i in 0..3 {
            let b = AXES[i].butees;
            let avant = self.q[i];
            self.q[i] = (self.q[i] + sens[i] * saut).clamp(b[0], b[1]);
            self.perdus[i] -= self.q[i] - avant;
        }
        self.noter(
            Gravite::Attention,
            format!("Arrêt net en plein mouvement : environ {saut:.2} mm de pas perdus. Un Home est nécessaire."),
        );
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    fn monde() -> Monde {
        Monde { q: [100.0, -100.0, 0.0], ..Default::default() }
    }

    #[test]
    fn capteurs_et_butees() {
        let mut m = monde();
        assert_eq!(m.entrees().limites, [false; 3]);
        m.suivre([-102.5, 101.0, 2.5], 1.0, 0.0);
        assert_eq!(m.entrees().limites, [true, false, true]);
        m.doigt[1] = true;
        assert_eq!(m.entrees().limites, [true; 3]);
        // au-delà de la butée, l'axe ne suit plus : la carte se trompe d'autant
        m.suivre([-10.0, 0.0, 0.0], 1.0, 0.0);
        assert_eq!(m.q[0], -3.5);
        assert!((m.perdus[0] + 9.0).abs() < 1e-9 && m.journal.len() == 1);
        // sans capteur au bout opposé, rien ne prévient la carte
        let mut m = monde();
        m.suivre([198.0, 0.0, 0.0], 1.0, 0.0);
        assert!(m.entrees().limites[0]);
        m.capteurs_opposes = false;
        assert!(!m.entrees().limites[0]);
    }

    #[test]
    fn palpeur() {
        let mut m = monde();
        m.suivre([0.0, 0.0, -58.0], 1.0, 0.0);
        assert!(!m.contact());
        m.cale = true;
        // sans la pince, le circuit reste ouvert, même en appui sur la cale
        m.suivre([0.0, 0.0, -0.4], 1.0, 0.0);
        assert!((m.bout() - 13.6).abs() < 1e-9 && !m.contact());
        m.pince = true;
        assert!(m.contact());
        m.suivre([0.0, 0.0, 1.0], 1.0, 0.0);
        assert!(!m.contact());
        m.cale_a_la_main = true;
        assert!(m.contact());
        // pince oubliée : la fraise écrase la cale et l'axe cale
        let mut m = monde();
        m.cale = true;
        m.suivre([0.0, 0.0, -65.0], 1.0, 0.0);
        assert!((m.bout() - 13.3).abs() < 1e-9 && m.perdus[2] < -5.0);
        assert_eq!(m.journal[0].1, Gravite::Casse);
    }

    #[test]
    fn usinage() {
        let mut m = monde();
        // broche lancée, puis une rainure de 20 mm à 2 mm de profondeur
        m.suivre([0.0, 0.0, -50.0], 5.0, 12000.0);
        assert!(m.broche > 11000.0);
        m.suivre([0.0, 0.0, -12.0], 5.0, 12000.0);
        for _ in 0..200 {
            m.suivre([0.1, 0.0, 0.0], 0.01, 12000.0);
        }
        let p = m.piece.as_ref().unwrap();
        assert_eq!(p.dessus(110.0, -100.0, 0.4), Some(10.0));
        assert_eq!(p.dessus(110.0, -97.0, 0.4), Some(12.0));
        // 20 mm x 3,175 mm x 2 mm, plus les bouts arrondis
        assert!((110.0..150.0).contains(&p.copeaux()), "{}", p.copeaux());
        assert!(m.journal.is_empty(), "{:?}", m.journal);
        // broche arrêtée dans la rainure : partir en travers casse la fraise
        for _ in 0..3 {
            m.suivre([0.0, 0.0, 0.0], 1.0, 0.0);
        }
        m.suivre([0.0, 3.0, 0.0], 1.0, 0.0);
        assert!(m.fraise_cassee);
    }

    #[test]
    fn broche_arretee_et_coupure() {
        let mut m = monde();
        m.suivre([0.0, 0.0, -65.0], 1.0, 0.0);
        assert!((m.bout() - 12.0).abs() < 1e-9 && !m.fraise_cassee);
        // arrêt d'urgence : plus rien ne bouge, la carte compte dans le vide
        let mut m = monde();
        m.urgence = true;
        m.suivre([10.0, 0.0, 0.0], 1.0, 12000.0);
        assert_eq!((m.q[0], m.perdus[0], m.broche), (100.0, 10.0, 0.0));
    }
}
