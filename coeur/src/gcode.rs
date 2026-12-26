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
    /// Numéro propre à chaque lecture, jamais redonné : sert à reconnaître un tracé déjà dessiné.
    /// 0 : aucun fichier.
    pub id: u64,
    /// Z le plus bas par rapport au zéro pièce, en mm.
    pub zmin: Option<f64>,
    pub trajet: Vec<Segment>,
    /// Le tour de la zone usinée : l'enveloppe convexe des passes, arcs compris.
    pub contour: Vec<[f32; 2]>,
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
/// Enveloppe convexe, dans le sens inverse des aiguilles d'une montre.
fn enveloppe(mut p: Vec<[f32; 2]>) -> Vec<[f32; 2]> {
    p.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    p.dedup();
    if p.len() < 3 {
        return p;
    }
    let cote = |p: &[[f32; 2]]| {
        let mut h: Vec<[f32; 2]> = vec![];
        for &c in p {
            while let [.., a, b] = h[..] {
                if (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]) > 0.0 {
                    break;
                }
                h.pop();
            }
            h.push(c);
        }
        h.pop();
        h
    };
    let mut h = cote(&p);
    p.reverse();
    h.extend(cote(&p));
    h
}
/// Retire les points presque alignés avec leurs voisins. Les arcs restent fins : à chaque angle marqué la CNC
/// ralentirait, et le tour serait saccadé.
fn alleger(mut h: Vec<[f32; 2]>) -> Vec<[f32; 2]> {
    while h.len() > 4 {
        let n = h.len();
        let ecart = |i: usize| {
            let (a, b, c) = (h[(i + n - 1) % n], h[i], h[(i + 1) % n]);
            let (u, v) = ([c[0] - a[0], c[1] - a[1]], [b[0] - a[0], b[1] - a[1]]);
            (u[0] * v[1] - u[1] * v[0]).abs() / u[0].hypot(u[1]).max(1e-6)
        };
        let (i, e) = (0..n).map(|i| (i, ecart(i))).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
        if e > 0.02 && n <= 600 {
            break;
        }
        h.remove(i);
    }
    h
}
/// Pour reconnaître un même contenu, pas pour la sécurité.
pub fn empreinte(texte: &str) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    texte.hash(&mut h);
    h.finish()
}

const MAX_SEGMENTS: usize = 120_000;

/// Découpe une ligne en mots : une lettre, puis son nombre. Les commentaires `( )` et `;` sont ignorés.
/// Les deux tampons servent d'une ligne à l'autre : aucune allocation par ligne.
#[derive(Default)]
struct Mots {
    mots: Vec<(char, f64)>,
    nombre: String,
}
impl Mots {
    fn fermer(&mut self, lettre: &mut Option<char>) {
        if let (Some(c), Ok(v)) = (lettre.take(), self.nombre.parse::<f64>()) {
            self.mots.push((c, v));
        }
        self.nombre.clear();
    }
    fn lire(&mut self, ligne: &str) -> &[(char, f64)] {
        self.mots.clear();
        self.nombre.clear();
        let (mut lettre, mut commentaire) = (None, false);
        // octet par octet : tout ce qui compte est en ASCII, le reste est ignoré
        for c in ligne.chars() {
            match c {
                '(' => commentaire = true,
                ')' => commentaire = false,
                _ if commentaire => {}
                ';' => break,
                c if c.is_ascii_alphabetic() => {
                    self.fermer(&mut lettre);
                    lettre = Some(c.to_ascii_uppercase());
                }
                c if c.is_ascii_digit() || matches!(c, '.' | '-' | '+') => self.nombre.push(c),
                _ => {}
            }
        }
        self.fermer(&mut lettre);
        &self.mots
    }
}

/// Les lignes en coordonnées machine (G28, G30, G53) ne comptent pas.
pub fn lire(texte: &str) -> Fichier {
    static SUIVANT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let mut f = Fichier { id: SUIVANT.fetch_add(1, std::sync::atomic::Ordering::Relaxed), ..Default::default() };
    let mut lecteur = Mots::default();
    let (mut absolu, mut unite, mut mode, mut a_plat) = (true, 1.0, 0, true);
    let mut bords: Vec<[f32; 2]> = vec![];
    let mut p: [Option<f64>; 3] = [None; 3];
    let total = texte.lines().count().max(1) as f32;
    for (i, ligne) in texte.lines().enumerate() {
        if ligne.trim_start().starts_with('%') {
            continue;
        }
        let m = lecteur.lire(ligne);
        let mut machine = false;
        for &(_, v) in m.iter().filter(|x| x.0 == 'G') {
            match (v * 10.0).round() as i32 {
                0 => mode = 0,
                10 => mode = 1,
                20 => mode = 2,
                30 => mode = 3,
                170 => a_plat = true,
                180 | 190 => a_plat = false,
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
        let (Some(ax), Some(ay), Some(az), Some(bx), Some(by), Some(bz)) =
            (avant[0], avant[1], avant[2], p[0], p[1], p[2])
        else {
            continue;
        };
        if !bouge {
            continue;
        }
        let rang = i as f32 / total;
        let mut trait_ = |a: [f64; 3], b: [f64; 3]| {
            let (a, b) = (a.map(|v| v as f32), b.map(|v| v as f32));
            if mode != 0 {
                bords.extend([[a[0], a[1]], [b[0], b[1]]]);
            }
            // le dessin est limité, pas le contour
            if f.trajet.len() <= MAX_SEGMENTS {
                f.trajet.push(Segment { a, b, rapide: mode == 0, rang });
            }
        };
        let (a, b) = ([ax, ay, az], [bx, by, bz]);
        let (ci, cj) = (val('I').unwrap_or(0.0), val('J').unwrap_or(0.0));
        if mode >= 2 && a_plat && (ci != 0.0 || cj != 0.0) {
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
            let n = ((tour.abs() * r.sqrt() * 4.0).ceil() as usize).clamp(2, 400);
            let mut q = a;
            for k in 1..=n {
                let t = k as f64 / n as f64;
                let s = if k == n {
                    b
                } else {
                    [cx + r * (a0 + tour * t).cos(), cy + r * (a0 + tour * t).sin(), az + (bz - az) * t]
                };
                trait_(q, s);
                q = s;
            }
        } else {
            trait_(a, b);
        }
        if bords.len() > 8192 {
            bords = enveloppe(bords);
        }
    }
    f.contour = alleger(enveloppe(bords));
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
    fn contour() {
        // les déplacements rapides ne comptent pas, les points intérieurs non plus
        let f = lire(
            "G90 G0 X-50 Y-50 Z5\nG0 X0 Y0\nG1 Z-1\nG1 X40\nG1 X20 Y5\nG1 X40 Y30\nG1 X0 Y30\nG1 X0 Y0\nG0 Z5\nG0 X90",
        );
        assert_eq!(f.contour, [[0.0, 0.0], [40.0, 0.0], [40.0, 30.0], [0.0, 30.0]]);
        // un cercle entier : son étendue vient de l'arc, pas des points écrits
        let c = lire("G90 G0 X64 Y0 Z5\nG1 Z-1\nG3 X64 Y0 I-64 J0").contour;
        assert!((100..=260).contains(&c.len()), "{}", c.len());
        assert!(c.iter().all(|p| (p[0].hypot(p[1]) - 64.0).abs() < 0.01));
        assert!(c.iter().any(|p| p[1] < -63.0) && c.iter().any(|p| p[0] < -63.0));
        // un arc vertical (G18) reste sur sa ligne
        assert_eq!(lire("G90 G0 X0 Y0 Z0\nG18 G2 X10 Z0 I5 K0").contour, [[0.0, 0.0], [10.0, 0.0]]);
        // long fichier : la fin compte aussi
        let long: String = (0..130_000).map(|i| format!("X{} Y{}\n", i % 7, i % 5)).collect();
        assert!(lire(&format!("G90 G0 X0 Y0 Z0\nG1\n{long}X99 Y0")).contour.contains(&[99.0, 0.0]));
        assert!(lire("G0 X1 Y1 Z1").contour.is_empty());
    }
    /// Mesure, pas contrôle : `cargo test --release vitesse -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn vitesse() {
        let mut g = String::from("G90 G21\nG0 X0 Y0 Z5\n");
        for i in 0..400_000 {
            let (x, y) = (i % 211, i % 97);
            g += &match i % 4 {
                0 => format!("G1 X{x}.125 Y{y}.5 Z-1.25 F900 (passe {i})\n"),
                1 => format!("X{y}.25 Y{x}.75\n"),
                2 => format!("G2 X{x} Y{y} I2.5 J-1.5\n"),
                _ => format!("G0 Z5 ; dégagement\nG0 X{x} Y{y}\n"),
            };
        }
        // le meilleur de cinq passages : la machine d'essai fait autre chose en même temps
        let mut meilleur = std::time::Duration::MAX;
        for _ in 0..5 {
            let debut = std::time::Instant::now();
            let f = lire(&g);
            meilleur = meilleur.min(debut.elapsed());
            assert!(f.trajet.len() > 100_000 && f.contour.len() > 3);
        }
        println!("{} Mo lus en {meilleur:?}", g.len() >> 20);
    }
    #[test]
    fn mots_et_commentaires() {
        let mut m = Mots::default();
        assert_eq!(m.lire("g1 x-1.5Y+2 (Z-9) f 1 0 0 ; X7"), [('G', 1.0), ('X', -1.5), ('Y', 2.0), ('F', 100.0)]);
        // le tampon ne garde rien de la ligne d'avant, même coupée au milieu d'un nombre
        assert_eq!(m.lire("X12"), [('X', 12.0)]);
        assert_eq!(m.lire("M30"), [('M', 30.0)]);
        assert_eq!(m.lire("X Y3"), [('Y', 3.0)]);
    }
    /// Deux lectures, même du même texte, ne portent jamais le même numéro : l'aperçu d'un fichier
    /// ne peut pas être pris pour celui d'un autre.
    #[test]
    fn numero_unique() {
        let (a, b) = (lire("G0 X1 Y1 Z1"), lire("G0 X1 Y1 Z1"));
        assert!(a.id != 0 && a.id != b.id);
        assert_eq!(Fichier::default().id, 0);
    }
    #[test]
    fn arcs() {
        let f = lire("G90 G0 X0 Y0 Z0\nG2 X10 Y0 I5 J0\nG3 X10 Y0 I-5 J0");
        let haut = f.trajet.iter().map(|s| s.b[1]).fold(0.0, f32::max);
        assert!((haut - 5.0).abs() < 0.05);
        assert_eq!(f.trajet.last().unwrap().b, [10.0, 0.0, 0.0]);
    }
}
