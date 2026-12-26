//! La vraie CNC, une LUNYEE 3018 Pro Ultra, mesurée sur photos et dessinée en CAO.
//! `cnc.bin` contient ses pièces déjà regroupées par axe mobile et par matière ; `outils/cuire_modele.py` le fabrique.

use super::formes::Forme;
use glam::Vec3;

static DONNEES: &[u8] = include_bytes!("cnc.bin");

/// Déplacement de chaque groupe, en mm, aux deux bouts de sa course : 295, 166 et 72 mm comme sur la machine.
pub const COURSES: [[f32; 2]; 3] = [[-147.5, 147.5], [-83.0, 83.0], [-10.0, 62.0]];
/// Axe de la broche (Z) et dessous de l'écrou (Y), dans le modèle.
pub const AXE: f32 = -3.0;
pub const ECROU: f32 = 85.0;
/// Dessus du plateau (Y), et bout de la fraise (Y) quand l'axe Z est tout en haut.
pub const PLATEAU: f32 = 56.0;
pub const BOUT: f32 = 128.0;
/// Rang de la matière de la fraise.
pub const FRAISE: usize = 10;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Groupe {
    Fixe,
    Table,
    X,
    Z,
    Tour,
}
pub struct Maille {
    pub groupe: Groupe,
    pub matiere: usize,
    pub forme: Forme,
}

struct Lecteur(&'static [u8]);
impl Lecteur {
    fn prendre<const N: usize>(&mut self) -> [u8; N] {
        let (a, b) = self.0.split_first_chunk().expect("cnc.bin est coupé");
        self.0 = b;
        *a
    }
    fn u32(&mut self) -> u32 {
        u32::from_le_bytes(self.prendre())
    }
}

pub fn lire() -> impl Iterator<Item = Maille> {
    let mut l = Lecteur(DONNEES);
    let n = l.u32();
    (0..n).map(move |_| {
        let [g, matiere] = l.prendre();
        let (sommets, indices) = (l.u32(), l.u32());
        let mut forme = Forme::default();
        for _ in 0..sommets {
            for _ in 0..3 {
                forme.sommets.push(i16::from_le_bytes(l.prendre()) as f32 / 50.0);
            }
            // normale octaédrique
            let [x, y] = l.prendre::<2>().map(|v| v as i8 as f32 / 127.0);
            let z = 1.0 - x.abs() - y.abs();
            let r = (-z).max(0.0);
            forme.sommets.extend(Vec3::new(x - r.copysign(x), y - r.copysign(y), z).normalize().to_array());
        }
        forme.faces.extend((0..indices).map(|_| u16::from_le_bytes(l.prendre()) as u32));
        let groupe = [Groupe::Fixe, Groupe::Table, Groupe::X, Groupe::Z, Groupe::Tour][g as usize];
        Maille { groupe, matiere: matiere as usize, forme }
    })
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn modele_lisible_et_leger() {
        let m: Vec<_> = lire().collect();
        let triangles: usize = m.iter().map(|m| m.forme.faces.len() / 3).sum();
        assert!((10_000..30_000).contains(&triangles), "{triangles}");
        assert!(m.len() < 40);
        for m in &m {
            let n = m.forme.sommets.len() as u32 / 6;
            assert!(m.forme.faces.iter().all(|i| *i < n));
            assert!(m.matiere <= FRAISE);
            for s in m.forme.sommets.chunks(6) {
                assert!((Vec3::new(s[3], s[4], s[5]).length() - 1.0).abs() < 1e-3);
            }
        }
        for g in [Groupe::Fixe, Groupe::Table, Groupe::X, Groupe::Z, Groupe::Tour] {
            assert!(m.iter().any(|m| m.groupe == g), "{g:?}");
        }
    }

    /// Bornes [bas, haut] d'un groupe sur un axe (0 = X, 1 = Y, 2 = Z).
    fn bornes(g: Groupe, axe: usize) -> [f32; 2] {
        lire()
            .filter(|m| m.groupe == g)
            .flat_map(|m| m.forme.sommets.chunks(6).map(|s| s[axe]).collect::<Vec<_>>())
            .fold([f32::MAX, f32::MIN], |b, v| [b[0].min(v), b[1].max(v)])
    }

    #[test]
    fn rien_ne_se_touche_en_bout_de_course() {
        // le chariot reste entre les flancs (194 mm de chaque côté)
        let x = bornes(Groupe::X, 0);
        assert!(x[0] + COURSES[0][0] > -194.0 && x[1] + COURSES[0][1] < 194.0, "{x:?}");
        // la fraise ne traverse pas le plateau
        assert_eq!((bornes(Groupe::Table, 1)[1], bornes(Groupe::Tour, 1)[0] + COURSES[2][1]), (PLATEAU, BOUT));
        assert!(
            bornes(Groupe::Tour, 1)[0] + COURSES[2][0] >= bornes(Groupe::Table, 1)[1],
            "{:?}",
            bornes(Groupe::Tour, 1)
        );
    }
}
