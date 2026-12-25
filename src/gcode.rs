//! Lecture d'un fichier G-code : profondeur la plus basse et trajet à dessiner.

pub struct Segment {
    pub a: [f32; 3],
    pub b: [f32; 3],
    pub rapide: bool,
    /// Rang de la ligne dans le fichier, de 0 à 1.
    pub rang: f32,
}

#[derive(Default)]
pub struct Fichier {
    /// Z le plus bas par rapport au zéro pièce, en mm.
    pub zmin: Option<f64>,
    pub trajet: Vec<Segment>,
}

impl Fichier {
    /// Largeur et profondeur de la zone usinée, en mm.
    pub fn etendue(&self) -> Option<[f32; 2]> {
        let (mut a, mut b) = ([f32::MAX; 2], [f32::MIN; 2]);
        for p in self.trajet.iter().filter(|s| !s.rapide).flat_map(|s| [s.a, s.b]) {
            for i in 0..2 {
                a[i] = a[i].min(p[i]);
                b[i] = b[i].max(p[i]);
            }
        }
        (a[0] <= b[0]).then(|| [b[0] - a[0], b[1] - a[1]])
    }
}
/// Pour reconnaître un même contenu, pas pour la sécurité.
pub fn empreinte(texte: &str) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    texte.hash(&mut h);
    h.finish()
}

const MAX_SEGMENTS: usize = 120_000;

fn mots(ligne: &str) -> Vec<(char, f64)> {
    let mut r = Vec::new();
    let (mut lettre, mut n, mut commentaire) = (None, String::new(), false);
    let mut fermer = |l: &mut Option<char>, n: &mut String| {
        if let (Some(c), Ok(v)) = (l.take(), n.parse::<f64>()) {
            r.push((c, v));
        }
        n.clear();
    };
    for c in ligne.chars() {
        match c {
            '(' => commentaire = true,
            ')' => commentaire = false,
            _ if commentaire => {}
            ';' => break,
            c if c.is_ascii_alphabetic() => {
                fermer(&mut lettre, &mut n);
                lettre = Some(c.to_ascii_uppercase());
            }
            c if c.is_ascii_digit() || matches!(c, '.' | '-' | '+') => n.push(c),
            _ => {}
        }
    }
    fermer(&mut lettre, &mut n);
    r
}

/// Les lignes en coordonnées machine (G28, G30, G53) ne comptent pas.
pub fn lire(texte: &str) -> Fichier {
    let mut f = Fichier::default();
    let (mut absolu, mut unite, mut mode) = (true, 1.0, 0);
    let mut p: [Option<f64>; 3] = [None; 3];
    let total = texte.lines().count().max(1) as f32;
    for (i, ligne) in texte.lines().enumerate() {
        if ligne.trim_start().starts_with('%') {
            continue;
        }
        let m = mots(ligne);
        let mut machine = false;
        for &(_, v) in m.iter().filter(|x| x.0 == 'G') {
            match (v * 10.0).round() as i32 {
                0 => mode = 0,
                10 => mode = 1,
                20 => mode = 2,
                30 => mode = 3,
                200 => unite = 25.4,
                210 => unite = 1.0,
                900 => absolu = true,
                910 => absolu = false,
                280 | 300 | 530 | 100 | 920 => machine = true,
                _ => {}
            }
        }
        let val = |c: char| m.iter().find(|x| x.0 == c).map(|x| x.1 * unite);
        if machine {
            for (k, c) in ['X', 'Y', 'Z'].into_iter().enumerate() {
                if val(c).is_some() {
                    p[k] = None;
                }
            }
            continue;
        }
        let avant = p;
        let mut bouge = false;
        for (k, c) in ['X', 'Y', 'Z'].into_iter().enumerate() {
            let Some(v) = val(c) else { continue };
            bouge = true;
            if absolu {
                p[k] = Some(v);
            } else if let Some(x) = p[k] {
                p[k] = Some(x + v);
            }
        }
        if let (Some(_), Some(z)) = (val('Z'), p[2]) {
            f.zmin = Some(f.zmin.map_or(z, |m: f64| m.min(z)));
        }
        let (Some(ax), Some(ay), Some(az), Some(bx), Some(by), Some(bz)) = (avant[0], avant[1], avant[2], p[0], p[1], p[2]) else { continue };
        if !bouge || f.trajet.len() > MAX_SEGMENTS {
            continue;
        }
        let rang = i as f32 / total;
        let mut trait_ = |a: [f64; 3], b: [f64; 3]| f.trajet.push(Segment { a: a.map(|v| v as f32), b: b.map(|v| v as f32), rapide: mode == 0, rang });
        let (a, b) = ([ax, ay, az], [bx, by, bz]);
        let (ci, cj) = (val('I').unwrap_or(0.0), val('J').unwrap_or(0.0));
        if mode >= 2 && (ci != 0.0 || cj != 0.0) {
            let (cx, cy) = (ax + ci, ay + cj);
            let (r, a0) = (ci.hypot(cj), (ay - cy).atan2(ax - cx));
            let mut tour = (by - cy).atan2(bx - cx) - a0;
            let plein = std::f64::consts::TAU;
            if mode == 2 && tour >= -1e-6 {
                tour -= plein;
            }
            if mode == 3 && tour <= 1e-6 {
                tour += plein;
            }
            let n = ((tour.abs() * r.sqrt() * 3.0).ceil() as usize).clamp(2, 64);
            let mut q = a;
            for k in 1..=n {
                let t = k as f64 / n as f64;
                let s = if k == n { b } else { [cx + r * (a0 + tour * t).cos(), cy + r * (a0 + tour * t).sin(), az + (bz - az) * t] };
                trait_(q, s);
                q = s;
            }
        } else {
            trait_(a, b);
        }
    }
    f
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn profondeur() {
        assert_eq!(lire("G90 G21\nG0 X0 Y0 Z5\nG1 Z-2.5 F100\nG28 G91 Z0\nG90\nM30").zmin, Some(-2.5));
        assert_eq!(lire("G90\nG0 Z5\nG91\nG1 Z-6\nG1 Z-1").zmin, Some(-2.0));
        assert_eq!(lire("G20\nG90 G1 Z-1").zmin, Some(-25.4));
        assert_eq!(lire("(Z-50)\nG1 Z-1 ; Z-9\nG53 G0 Z-70").zmin, Some(-1.0));
        assert_eq!(lire("G28 G91 Z0\nM5").zmin, None);
    }
    #[test]
    fn arcs() {
        let f = lire("G90 G0 X0 Y0 Z0\nG2 X10 Y0 I5 J0\nG3 X10 Y0 I-5 J0");
        let haut = f.trajet.iter().map(|s| s.b[1]).fold(0.0, f32::max);
        assert!((haut - 5.0).abs() < 0.05);
        assert_eq!(f.trajet.last().unwrap().b, [10.0, 0.0, 0.0]);
    }
}
