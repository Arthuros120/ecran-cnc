//! La CNC, et une petite scène animée par étape de la préparation.

use super::formes::{self as f, Forme};
use super::modele::{self, Groupe};
use glam::{Mat4, Vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Clip {
    Machine,
    /// La machine du jumeau numérique : avec la cale et la pince, posées ou non.
    Jumeau,
    Home,
    Piece,
    Zero,
    Fraise,
    Contact,
    Palper,
    Retirer,
}
impl Clip {
    /// Durée d'une boucle, en secondes.
    pub fn duree(self) -> f32 {
        match self {
            Clip::Home => 5.0,
            Clip::Machine | Clip::Jumeau => 1.0,
            _ => 4.5,
        }
    }
    /// Instant parlant, pour l'image fixe.
    pub fn pose(self) -> f32 {
        match self {
            Clip::Home => 0.2,
            Clip::Piece => 0.8,
            Clip::Zero => 0.8,
            Clip::Fraise => 0.85,
            Clip::Contact => 0.55,
            Clip::Palper => 0.45,
            Clip::Retirer => 0.3,
            Clip::Machine | Clip::Jumeau => 0.0,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Motif {
    Uni = 0,
    Bois = 1,
    Brosse = 2,
    /// Flèches et repères : couleur pleine, sans lumière ni ombre portée.
    Plat = 3,
    Sol = 4,
    /// Filets d'une vis-mère.
    Filet = 5,
}
#[derive(Clone, Copy)]
pub struct Matiere {
    pub couleur: [f32; 3],
    pub metal: f32,
    pub rugueux: f32,
    pub motif: Motif,
}
const fn m(c: u32, metal: f32, rugueux: f32, motif: Motif) -> Matiere {
    Matiere {
        couleur: [(c >> 16 & 255) as f32 / 255.0, (c >> 8 & 255) as f32 / 255.0, (c & 255) as f32 / 255.0],
        metal,
        rugueux,
        motif,
    }
}
use Motif::*;
const NOIR: Matiere = m(0x262B31, 0.35, 0.42, Uni);
const ALU: Matiere = m(0xC9CED3, 0.9, 0.34, Brosse);
const ACIER: Matiere = m(0xE4E8EC, 1.0, 0.16, Uni);
pub const BOIS: Matiere = m(0xC98F4E, 0.0, 0.7, Bois);
const JAUNE: Matiere = m(0xFFB81C, 0.2, 0.32, Uni);
const ROUGE: Matiere = m(0xD8262F, 0.0, 0.35, Uni);
const SOMBRE: Matiere = m(0x3A4148, 0.6, 0.4, Uni);
const CARBURE: Matiere = m(0xB9C0C8, 0.95, 0.22, Uni);
/// Les matières du modèle, dans l'ordre de `outils/cuire_modele.py`. Teintes relevées sur la machine.
const MODELE: [Matiere; 11] = [
    m(0xCB7A33, 0.8, 0.34, Uni), // aluminium anodisé cuivre
    ALU,
    ACIER,
    m(0x1E2125, 0.1, 0.55, Uni), // plastique noir
    m(0xA4A9AE, 0.95, 0.3, Filet),
    m(0x17191C, 0.3, 0.3, Uni), // moteurs et broche
    JAUNE,
    ROUGE,
    m(0xF1F1EC, 0.0, 0.5, Uni),
    m(0x39444E, 0.3, 0.12, Uni), // afficheur
    m(0xC2954C, 0.8, 0.3, Uni),  // fraise
];
const PLAT: Matiere = m(0xFFB81C, 0.0, 1.0, Plat);
const BLANC: Matiere = m(0xFFFFFF, 0.0, 1.0, Plat);

pub type Noeud = usize;
pub struct Objet {
    pub forme: usize,
    pub matiere: Matiere,
    pub noeud: Noeud,
}
struct Pose {
    parent: Option<Noeud>,
    fixe: Mat4,
    visible: bool,
}
pub struct Scene {
    noeuds: Vec<Pose>,
    pub objets: Vec<Objet>,
    pub formes: Vec<Forme>,
    pub oeil: Vec3,
    pub vise: Vec3,
    pub soleil: Vec3,
    /// Demi-largeur couverte par l'ombre.
    pub etendue: f32,
    n: Noms,
    pub clip: Clip,
}
/// Les pièces mobiles, selon la scène.
#[derive(Default)]
struct Noms {
    x: Noeud,
    z: Noeud,
    table: Noeud,
    broche: Noeud,
    fraise: Noeud,
    autres: Vec<Noeud>,
}

fn t(x: f32, y: f32, z: f32) -> Mat4 {
    Mat4::from_translation(Vec3::new(x, y, z))
}
fn lis(a: f32, b: f32, t: f32) -> f32 {
    let t = ((t - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Scene {
    fn vide(clip: Clip, oeil: [f32; 3], vise: [f32; 3], soleil: [f32; 3], etendue: f32) -> Self {
        Scene {
            noeuds: vec![Pose { parent: None, fixe: Mat4::IDENTITY, visible: true }],
            objets: vec![],
            formes: vec![],
            oeil: oeil.into(),
            vise: vise.into(),
            soleil: Vec3::from(soleil).normalize(),
            etendue,
            n: Noms::default(),
            clip,
        }
    }
    fn groupe(&mut self, parent: Noeud, m: Mat4) -> Noeud {
        self.noeuds.push(Pose { parent: Some(parent), fixe: m, visible: true });
        self.noeuds.len() - 1
    }
    fn pose(&mut self, p: Noeud, forme: Forme, matiere: Matiere, m: Mat4) -> Noeud {
        self.formes.push(forme);
        let noeud = if m == Mat4::IDENTITY { p } else { self.groupe(p, m) };
        self.objets.push(Objet { forme: self.formes.len() - 1, matiere, noeud });
        noeud
    }
    #[allow(clippy::too_many_arguments)]
    fn boite(&mut self, p: Noeud, w: f32, h: f32, d: f32, m: Matiere, x: f32, y: f32, z: f32, r: f32) -> Noeud {
        self.pose(p, f::boite(w, h, d, r), m, t(x, y, z))
    }
    #[allow(clippy::too_many_arguments)]
    fn cyl(&mut self, p: Noeud, r: f32, h: f32, m: Matiere, x: f32, y: f32, z: f32, axe: char) -> Noeud {
        self.pose(p, f::cylindre(r, r, h), m, t(x, y, z) * selon(axe))
    }
    pub fn monde(&self, mut n: Noeud) -> Option<Mat4> {
        let mut r = Mat4::IDENTITY;
        loop {
            let p = &self.noeuds[n];
            if !p.visible {
                return None;
            }
            r = p.fixe * r;
            match p.parent {
                Some(q) => n = q,
                None => return Some(r),
            }
        }
    }
    fn mettre(&mut self, n: Noeud, m: Mat4) {
        self.noeuds[n].fixe = m;
    }
    fn voir(&mut self, n: Noeud, v: bool) {
        self.noeuds[n].visible = v;
    }

    // ---------- pièces ----------

    fn fleche(&mut self, l: f32, r: f32, mat: Matiere) -> Noeud {
        let g = self.groupe(0, Mat4::IDENTITY);
        self.pose(g, f::cylindre(r, r, l - r * 4.0), mat, t(0.0, (l - r * 4.0) / 2.0, 0.0));
        self.pose(g, f::cone(r * 2.7, r * 5.0), mat, t(0.0, l - r * 2.5, 0.0));
        g
    }
    /// Les mailles d'un groupe du modèle de la vraie machine.
    fn mailles(&mut self, p: Noeud, groupe: Groupe, garder: impl Fn(usize) -> bool) {
        for m in modele::lire().filter(|m| m.groupe == groupe && garder(m.matiere)) {
            self.pose(p, m.forme, MODELE[m.matiere], Mat4::IDENTITY);
        }
    }
    fn broche(&mut self, p: Noeud, m: Mat4) -> Noeud {
        // origine : dessous de l'écrou
        let g = self.groupe(p, m);
        let fr = self.groupe(g, t(0.0, -26.0, 0.0));
        self.pose(fr, f::fraise(3.0, 20.0, 1.35), CARBURE, Mat4::IDENTITY);
        self.cyl(fr, 3.0, 24.0, CARBURE, 0.0, 32.0, 0.0, 'y');
        self.n.fraise = fr;
        let c = self.groupe(g, t(0.0, -modele::ECROU, -modele::AXE));
        self.mailles(c, Groupe::Tour, |m| m != modele::FRAISE);
        self.mailles(c, Groupe::Z, |_| true);
        g
    }
    /// Plateau de la machine : une plaque d'aluminium percée de trous M6.
    fn plateau(&mut self, p: Noeud, y: f32) {
        self.boite(p, 298.0, 9.0, 172.0, ALU, 0.0, y - 4.5, 0.0, 1.5);
        let trous = (0..30).map(|i| (-135.0 + 54.0 * (i % 6) as f32, -70.0 + 35.0 * (i / 6) as f32));
        self.pose(p, f::pastilles(trous, 3.0, y + 0.05), SOMBRE, Mat4::IDENTITY);
    }
    /// La machine réelle : voir `modele.rs`.
    fn machine(&mut self) {
        let table = self.groupe(0, Mat4::IDENTITY);
        let x = self.groupe(0, Mat4::IDENTITY);
        let z = self.groupe(x, Mat4::IDENTITY);
        // tourne sur l'axe de la broche
        let b = self.groupe(z, t(0.0, 0.0, modele::AXE));
        let tour = self.groupe(b, t(0.0, 0.0, -modele::AXE));
        for (n, g) in [(0, Groupe::Fixe), (table, Groupe::Table), (x, Groupe::X), (z, Groupe::Z), (tour, Groupe::Tour)]
        {
            self.mailles(n, g, |_| true);
        }
        self.pose(0, f::sol(700.0), m(0, 0.0, 1.0, Sol), t(0.0, -4.0, 0.0));
        (self.n.x, self.n.z, self.n.table, self.n.broche) = (x, z, table, b);
    }
    /// Position 0 à 1 sur chaque axe : X vers la droite, Y vers le fond, Z vers le haut.
    pub fn placer(&mut self, p: [f32; 3]) {
        let [x, y, z] = modele::COURSES;
        let a = |c: [f32; 2], p: f32| c[0] + (c[1] - c[0]) * p;
        self.mettre(self.n.x, t(a(x, p[0]), 0.0, 0.0));
        self.mettre(self.n.table, t(0.0, 0.0, a(y, p[1])));
        self.mettre(self.n.z, t(0.0, a(z, p[2]), 0.0));
    }
    /// Le jumeau : `q` est la vraie position des axes, en mm depuis le Home (X à droite, Y au fond, Z en haut).
    /// `cale` : hauteur de ce qui la porte au-dessus du plateau, si elle est posée. `tour` : angle de la broche.
    pub fn placer_jumeau(&mut self, q: [f32; 3], cale: Option<f32>, pince: bool, tour: f32) {
        let [x, y, z] = modele::COURSES;
        self.mettre(self.n.x, t(x[0] + q[0], 0.0, 0.0));
        self.mettre(self.n.table, t(0.0, 0.0, y[1] + q[1]));
        self.mettre(self.n.z, t(0.0, z[1] + q[2], 0.0));
        self.mettre(self.n.broche, t(0.0, 0.0, modele::AXE) * Mat4::from_rotation_y(tour));
        let (c, p) = (self.n.autres[0], self.n.autres[1]);
        self.voir(c, cale.is_some());
        // sous la fraise, dans le repère du plateau ; la vraie cale fait 1,6 mm, le dessin 3
        let [px, pz] = sur_table([q[0], q[1]]);
        self.mettre(
            c,
            t(px, modele::PLATEAU + cale.unwrap_or(0.0), pz) * Mat4::from_scale(Vec3::new(1.0, 1.6 / 3.0, 1.0)),
        );
        self.voir(p, pince);
        self.mettre(p, t(2.0, modele::ECROU - 9.0, modele::AXE));
    }
    /// Où se trouve le plateau, qui porte la pièce.
    pub fn repere_table(&self) -> Mat4 {
        self.monde(self.n.table).unwrap_or(Mat4::IDENTITY)
    }
    fn pince(&mut self, p: Noeud, m: Mat4) -> Noeud {
        let g = self.groupe(p, m);
        for s in [-1.0, 1.0] {
            self.pose(g, f::boite(26.0, 4.0, 8.0, 1.5), ACIER, t(14.0, 3.2 * s, 0.0) * Mat4::from_rotation_z(0.12 * s));
        }
        self.boite(g, 24.0, 13.0, 11.0, ROUGE, 36.0, 0.0, 0.0, 4.0);
        self.pose(
            g,
            f::cable(&[[48., 0., 0.], [62., 2., 2.], [74., -10., 8.], [84., -34., 14.], [110., -44., 22.]], 2.0),
            ROUGE,
            Mat4::IDENTITY,
        );
        g
    }
    fn cale(&mut self) -> Noeud {
        let g = self.groupe(0, Mat4::IDENTITY);
        self.boite(g, 44.0, 3.0, 30.0, JAUNE, 0.0, 1.5, 0.0, 0.8);
        self.pose(
            g,
            f::cable(&[[-20., 2., 4.], [-34., 6., 8.], [-52., 2., 14.], [-80., 1.5, 22.]], 1.6),
            NOIR,
            Mat4::IDENTITY,
        );
        g
    }

    pub fn nouvelle(clip: Clip) -> Self {
        let pres = |oeil, vise| {
            let mut s = Scene::vide(clip, oeil, vise, [170.0, 230.0, 130.0], 130.0);
            s.plateau(0, 0.0);
            s.boite(0, 110.0, 18.0, 80.0, BOIS, 0.0, 9.0, 0.0, 1.5);
            s.n.broche = s.broche(0, Mat4::IDENTITY);
            s
        };
        match clip {
            Clip::Machine | Clip::Home => {
                let mut s = Scene::vide(clip, [655.0, 485.0, 930.0], [36.0, 134.0, -6.0], [420.0, 620.0, 420.0], 430.0);
                s.machine();
                if clip == Clip::Home {
                    let a = s.fleche(70.0, 6.0, PLAT);
                    let b = s.fleche(80.0, 6.0, PLAT);
                    s.n.autres = vec![a, b];
                }
                s
            }
            Clip::Jumeau => {
                let mut s = Scene::vide(clip, [655.0, 485.0, 930.0], [36.0, 134.0, -6.0], [420.0, 620.0, 420.0], 430.0);
                s.machine();
                let cale = s.cale();
                s.noeuds[cale].parent = Some(s.n.table);
                let pince = s.pince(s.n.z, Mat4::IDENTITY);
                s.n.autres = vec![cale, pince];
                s
            }
            Clip::Piece => {
                let mut s = Scene::vide(clip, [185.0, 305.0, 262.0], [8.0, 4.0, -4.0], [190.0, 240.0, 110.0], 130.0);
                s.plateau(0, 0.0);
                s.boite(0, 150.0, 14.0, 14.0, NOIR, -2.0, 7.0, 54.0, 2.0);
                s.boite(0, 14.0, 14.0, 122.0, NOIR, -70.0, 7.0, 0.0, 2.0);
                let p = s.boite(0, 110.0, 18.0, 80.0, BOIS, 0.0, 9.0, 0.0, 1.5);
                s.n.autres.push(p);
                for _ in 0..2 {
                    let b = s.groupe(0, Mat4::IDENTITY);
                    s.boite(b, 46.0, 6.0, 18.0, ACIER, 0.0, 0.0, 0.0, 2.0);
                    s.cyl(b, 4.0, 30.0, ACIER, 8.0, 3.0, 0.0, 'y');
                    s.pose(b, f::cylindre(11.0, 9.0, 12.0), NOIR, t(8.0, 14.0, 0.0));
                    s.n.autres.push(b);
                }
                for _ in 0..2 {
                    let f = s.fleche(38.0, 3.0, PLAT);
                    s.n.autres.push(f);
                }
                s
            }
            Clip::Zero => {
                let mut s = pres([120.0, 190.0, 230.0], [-14.0, 18.0, 10.0]);
                let x = s.fleche(140.0, 2.0, BLANC);
                s.mettre(x, t(-55.0, 19.5, 40.0) * Mat4::from_rotation_z(-FRAC_PI_2));
                let y = s.fleche(108.0, 2.0, BLANC);
                s.mettre(y, t(-55.0, 19.5, 40.0) * Mat4::from_rotation_x(-FRAC_PI_2));
                let c = s.pose(0, f::tore(10.0, 1.7), PLAT, t(-55.0, 19.8, 40.0));
                s.n.autres = vec![c];
                s
            }
            Clip::Fraise => {
                let mut s = pres([130.0, 85.0, 235.0], [4.0, 46.0, 0.0]);
                let h = s.fleche(10.0, 1.2, PLAT);
                let b = s.fleche(10.0, 1.2, PLAT);
                s.mettre(h, t(20.0, 28.0, 10.0));
                s.mettre(b, t(20.0, 28.0, 10.0) * Mat4::from_rotation_z(PI));
                s.n.autres = vec![h, b];
                s
            }
            Clip::Contact => {
                let mut s = pres([130.0, 85.0, 235.0], [6.0, 50.0, 0.0]);
                s.mettre(s.n.broche, t(0.0, 74.0, 0.0));
                s.pince(0, t(2.0, 64.0, 0.0));
                let c = s.cale();
                let e = s.groupe(0, t(0.0, 47.0, 0.0));
                for i in 0..8 {
                    let a = i as f32 / 8.0 * TAU + 0.2;
                    s.pose(
                        e,
                        f::cylindre(1.3, 1.3, 9.0),
                        PLAT,
                        Mat4::from_rotation_y(-a) * t(16.0, 0.0, 0.0) * Mat4::from_rotation_z(FRAC_PI_2),
                    );
                }
                s.n.autres = vec![c, e];
                s
            }
            Clip::Palper => {
                let mut s = pres([130.0, 85.0, 235.0], [6.0, 46.0, 0.0]);
                s.pince(s.n.broche, t(2.0, -10.0, 0.0));
                let c = s.cale();
                s.mettre(c, t(0.0, 18.0, 0.0));
                let a = s.fleche(26.0, 2.2, PLAT);
                let e = s.pose(0, f::tore(9.0, 1.5), PLAT, t(0.0, 22.0, 0.0));
                s.n.autres = vec![a, e];
                s
            }
            Clip::Retirer => {
                let mut s = pres([130.0, 85.0, 235.0], [8.0, 46.0, 0.0]);
                s.mettre(s.n.broche, t(0.0, 66.0, 0.0));
                let p = s.pince(0, Mat4::IDENTITY);
                let c = s.cale();
                s.n.autres = vec![p, c];
                s
            }
        }
    }

    /// `k` : avancement de la boucle, de 0 à 1.
    pub fn animer(&mut self, k: f32) {
        let a = self.n.autres.clone();
        let b = self.n.broche;
        match self.clip {
            Clip::Machine | Clip::Jumeau => {}
            Clip::Home => {
                let (z, x, r) = (lis(0.05, 0.35, k), lis(0.4, 0.75, k), 1.0 - lis(0.93, 1.0, k));
                let px = 0.79 * (1.0 - x * r);
                self.placer([px, 0.05 + 0.95 * x * r, z * r]);
                let ax = -147.5 + 295.0 * px;
                self.voir(a[0], k < 0.38);
                self.mettre(a[0], t(ax + 62.0, 150.0, 40.0));
                self.voir(a[1], k > 0.38 && k < 0.8);
                self.mettre(a[1], t(ax - 52.0, 190.0, 40.0) * Mat4::from_rotation_z(FRAC_PI_2));
            }
            Clip::Piece => {
                let r = lis(0.95, 1.0, k);
                let (e, s) = (1.0 - lis(0.05, 0.42, k) + r, lis(0.5, 0.72, k) * (1.0 - r));
                let (px, pz) = (-8.0 + 22.0 * e, 7.0 - 20.0 * e);
                self.mettre(a[0], t(px, 9.0, pz));
                self.mettre(a[1], t(54.0, 64.0 - 41.0 * s, 8.0));
                self.mettre(a[2], t(-6.0, 64.0 - 41.0 * s, -38.0) * Mat4::from_rotation_y(FRAC_PI_2));
                for (i, v) in [(1, k > 0.46), (2, k > 0.46), (3, k < 0.45), (4, k < 0.45)] {
                    self.voir(a[i], v);
                }
                self.mettre(a[3], t(px + 92.0, 12.0, pz) * Mat4::from_rotation_z(FRAC_PI_2));
                self.mettre(a[4], t(px, 12.0, pz - 78.0) * Mat4::from_rotation_x(FRAC_PI_2));
            }
            Clip::Zero => {
                let v = lis(0.05, 0.55, k) - lis(0.94, 1.0, k);
                self.mettre(
                    b,
                    t(
                        -55.0 + 62.0 * (1.0 - v),
                        60.0 - 11.0 * lis(0.55, 0.75, k) * (1.0 - lis(0.92, 1.0, k)),
                        40.0 - 46.0 * (1.0 - v),
                    ),
                );
                let s = 1.0 + if (0.72..0.94).contains(&k) { 0.22 * (k * PI * 6.0).sin().max(0.0) } else { 0.0 };
                self.mettre(a[0], t(-55.0, 19.8, 40.0) * Mat4::from_scale(Vec3::splat(s)));
            }
            Clip::Fraise => {
                let fin = 1.0 - lis(0.96, 1.0, k);
                let (v, d) = (lis(0.05, 0.35, k) * fin, lis(0.45, 0.75, k) * fin);
                self.mettre(self.n.fraise, t(0.0, -26.0 - 32.0 * (1.0 - v), 0.0) * Mat4::from_rotation_y(v * 5.0));
                self.mettre(b, t(0.0, 84.0 - 20.0 * d, 0.0));
                for n in a {
                    self.voir(n, k > 0.75 && k < 0.96);
                }
            }
            Clip::Contact => {
                let v = lis(0.1, 0.4, k) - lis(0.7, 0.95, k);
                self.mettre(
                    a[0],
                    t(-34.0 * (1.0 - v), 28.0 + 17.0 * v, 10.0 * (1.0 - v)) * Mat4::from_rotation_z(0.16 * (1.0 - v)),
                );
                self.voir(a[1], k > 0.4 && k < 0.7);
            }
            Clip::Palper => {
                let v = lis(0.08, 0.5, k) - lis(0.64, 0.9, k);
                self.mettre(b, t(0.0, 66.0 - 19.0 * v, 0.0));
                self.voir(a[0], k < 0.5);
                self.mettre(a[0], t(-32.0, 72.0 - 19.0 * v, 0.0) * Mat4::from_rotation_z(PI));
                self.voir(a[1], k > 0.5 && k < 0.66);
                self.mettre(
                    a[1],
                    t(0.0, 22.0, 0.0) * Mat4::from_scale(Vec3::new(1.0 + (k - 0.5) * 5.0, 1.0, 1.0 + (k - 0.5) * 5.0)),
                );
            }
            Clip::Retirer => {
                let (v, d) = (lis(0.08, 0.42, k), lis(0.48, 0.85, k));
                self.mettre(a[0], t(2.0 + 150.0 * v, 56.0 + 16.0 * v, 0.0));
                self.mettre(a[1], t(-150.0 * d, 18.0 + 8.0 * (d * PI).sin(), 30.0 * d));
                self.voir(a[0], v < 0.995);
                self.voir(a[1], d < 0.995);
            }
        }
    }
}
fn selon(axe: char) -> Mat4 {
    match axe {
        'x' => Mat4::from_rotation_z(FRAC_PI_2),
        'z' => Mat4::from_rotation_x(FRAC_PI_2),
        _ => Mat4::IDENTITY,
    }
}

/// Le point du plateau qui se trouve sous la fraise quand la machine est en (x, y), en mm depuis le Home.
pub fn sur_table(q: [f32; 2]) -> [f32; 2] {
    [modele::COURSES[0][0] + q[0], modele::AXE - modele::COURSES[1][1] - q[1]]
}
