//! Formes de base, en mm, axe Y vers le haut.

use glam::{Vec2, Vec3};
use std::f32::consts::{PI, TAU};

/// Position puis normale, six nombres par sommet.
#[derive(Default)]
pub struct Forme {
    pub sommets: Vec<f32>,
    pub faces: Vec<u32>,
}

impl Forme {
    fn point(&mut self, p: Vec3, n: Vec3) -> u32 {
        self.sommets.extend([p.x, p.y, p.z, n.x, n.y, n.z]);
        (self.sommets.len() / 6 - 1) as u32
    }
    fn carre(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.faces.extend([a, b, c, a, c, d]);
    }
}

/// Boîte aux arêtes arrondies, centrée.
pub fn boite(w: f32, h: f32, d: f32, r: f32) -> Forme {
    let m = Vec3::new(w, h, d) / 2.0;
    let r = r.min(m.min_element() * 0.95);
    let k = if r > 1.5 { 3 } else { 2 };
    let interieur = m - Vec3::splat(r);
    let mut f = Forme::default();
    for axe in 0..3 {
        for s in [-1.0f32, 1.0] {
            let (u, v) = ((axe + 1) % 3, (axe + 2) % 3);
            let pas = |i: usize, t: f32| {
                if i <= k {
                    -t + r * i as f32 / k as f32
                } else {
                    t - r + r * (i - k - 1) as f32 / k as f32
                }
            };
            let n = 2 * k + 2;
            let base = (f.sommets.len() / 6) as u32;
            for i in 0..n {
                for j in 0..n {
                    let mut p = Vec3::ZERO;
                    (p[axe], p[u], p[v]) = (s * m[axe], pas(i, m[u]), pas(j, m[v]));
                    let c = p.clamp(-interieur, interieur);
                    let normale = (p - c).normalize_or(Vec3::Y);
                    f.point(c + normale * r, normale);
                }
            }
            for i in 0..n as u32 - 1 {
                for j in 0..n as u32 - 1 {
                    let a = base + i * n as u32 + j;
                    let q = [a, a + n as u32, a + n as u32 + 1, a + 1];
                    if s > 0.0 {
                        f.carre(q[0], q[1], q[2], q[3])
                    } else {
                        f.carre(q[0], q[3], q[2], q[1])
                    }
                }
            }
        }
    }
    f
}

/// Profil (rayon, hauteur) tourné autour de Y, chaque segment gardant ses arêtes vives.
fn tour(profil: &[Vec2], cotes: usize) -> Forme {
    let mut f = Forme::default();
    for s in profil.windows(2) {
        let d = s[1] - s[0];
        let n = Vec2::new(d.y, -d.x).normalize_or_zero();
        let base = (f.sommets.len() / 6) as u32;
        for i in 0..=cotes {
            let (sn, cs) = (i as f32 / cotes as f32 * TAU).sin_cos();
            for p in s {
                f.point(Vec3::new(p.x * cs, p.y, p.x * sn), Vec3::new(n.x * cs, n.y, n.x * sn));
            }
        }
        for i in 0..cotes as u32 {
            let a = base + 2 * i;
            f.carre(a, a + 1, a + 3, a + 2);
        }
    }
    f
}
/// Cylindre centré ; `bas` et `haut` sont ses rayons. Petit chanfrein pour accrocher la lumière.
pub fn cylindre(bas: f32, haut: f32, h: f32) -> Forme {
    let b = (bas.max(haut) * 0.12).min(h * 0.2).min(0.8);
    let (y, b0, b1) = (h / 2.0, b.min(bas * 0.5), b.min(haut * 0.5));
    let p = [(0.0, -y), (bas - b0, -y), (bas, -y + b), (haut, y - b), (haut - b1, y), (0.0, y)];
    tour(&p.map(Vec2::from), if bas.max(haut) > 12.0 { 48 } else { 28 })
}
pub fn cone(r: f32, h: f32) -> Forme {
    tour(&[(0.0, -h / 2.0), (r, -h / 2.0), (0.0, h / 2.0)].map(Vec2::from), 28)
}
/// Tore autour de Y.
pub fn tore(grand: f32, petit: f32) -> Forme {
    balayage(
        &(0..=48)
            .map(|i| {
                let (s, c) = (i as f32 / 48.0 * TAU).sin_cos();
                Vec3::new(grand * c, 0.0, grand * s)
            })
            .collect::<Vec<_>>(),
        petit,
    )
}
/// Câble qui passe par les points donnés.
pub fn cable(points: &[[f32; 3]], r: f32) -> Forme {
    let p: Vec<Vec3> = points.iter().map(|p| Vec3::from(*p)).collect();
    let pt = |i: isize| p[i.clamp(0, p.len() as isize - 1) as usize];
    let mut ligne = Vec::new();
    for i in 0..p.len() as isize - 1 {
        let (a, b, c, d) = (pt(i - 1), pt(i), pt(i + 1), pt(i + 2));
        for k in 0..10 {
            let t = k as f32 / 10.0;
            ligne.push(
                0.5 * (2.0 * b
                    + (c - a) * t
                    + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t
                    + (3.0 * b - a - 3.0 * c + d) * t * t * t),
            );
        }
    }
    ligne.push(p[p.len() - 1]);
    balayage(&ligne, r)
}
fn balayage(l: &[Vec3], r: f32) -> Forme {
    const N: u32 = 12;
    let mut f = Forme::default();
    let ferme = l[0].distance(l[l.len() - 1]) < 1e-3;
    for (i, p) in l.iter().enumerate() {
        let (a, b) = match i {
            0 if ferme => (l[l.len() - 2], l[1]),
            i if i == l.len() - 1 && ferme => (l[l.len() - 2], l[1]),
            i => (l[i.saturating_sub(1)], l[(i + 1).min(l.len() - 1)]),
        };
        let t = (b - a).normalize();
        let u = t.cross(if t.y.abs() > 0.95 { Vec3::X } else { Vec3::Y }).normalize();
        let v = t.cross(u);
        for k in 0..=N {
            let (s, c) = (k as f32 / N as f32 * TAU).sin_cos();
            let n = u * c + v * s;
            f.point(*p + n * r, n);
        }
    }
    for i in 0..l.len() as u32 - 1 {
        for k in 0..N {
            let a = i * (N + 1) + k;
            f.carre(a, a + 1, a + N + 2, a + N + 1);
        }
    }
    f
}
/// Fraise à deux dents : section en S vrillée, pointe en y = 0.
pub fn fraise(r: f32, h: f32, tours: f32) -> Forme {
    const N: usize = 48;
    const K: usize = 72;
    let p = |i: usize, j: usize| {
        let a = (i % N) as f32 / N as f32 * TAU;
        let q = (a % PI) / PI;
        let rr = r * if q < 0.34 { 1.0 } else { 0.52 + 0.48 * ((q - 0.34) / 0.66 * 2.0 - 1.0).abs().powf(1.6) };
        let (s, c) = (a + j as f32 / K as f32 * tours * TAU).sin_cos();
        Vec3::new(rr * c, j as f32 / K as f32 * h, rr * s)
    };
    let mut f = Forme::default();
    for j in 0..=K {
        for i in 0..=N {
            let n = (p(i, (j + 1).min(K)) - p(i, j.saturating_sub(1))).cross(p(i + 1, j) - p(i + N - 1, j)).normalize();
            f.point(p(i, j), n);
        }
    }
    for j in 0..K as u32 {
        for i in 0..N as u32 {
            let a = j * (N as u32 + 1) + i;
            f.carre(a, a + N as u32 + 1, a + N as u32 + 2, a + 1);
        }
    }
    let c = f.point(Vec3::Y * 0.5, -Vec3::Y);
    let bord: Vec<u32> = (0..=N).map(|i| f.point(p(i, 0), -Vec3::Y)).collect();
    for b in bord.windows(2) {
        f.faces.extend([c, b[0], b[1]]);
    }
    f
}
/// Sol horizontal qui ne reçoit que l'ombre.
pub fn sol(t: f32) -> Forme {
    let mut f = Forme::default();
    let k = [(-t, -t), (-t, t), (t, t), (t, -t)].map(|(x, z)| f.point(Vec3::new(x, 0.0, z), Vec3::Y));
    f.carre(k[0], k[1], k[2], k[3]);
    f
}
/// Pastilles posées à plat aux points (x, z), à la hauteur `y` : des trous vus de dessus, en un seul dessin.
pub fn pastilles(points: impl Iterator<Item = (f32, f32)>, r: f32, y: f32) -> Forme {
    let mut f = Forme::default();
    for (x, z) in points {
        let c = f.point(Vec3::new(x, y, z), Vec3::Y);
        for i in 0..=16 {
            let (s, k) = (i as f32 / 16.0 * TAU).sin_cos();
            f.point(Vec3::new(x + r * k, y, z + r * s), Vec3::Y);
        }
        for i in 1..=16 {
            f.faces.extend([c, c + i + 1, c + i]);
        }
    }
    f
}
