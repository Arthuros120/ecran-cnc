//! Rendu 3D en temps réel : lumière physique, ombres douces, anticrénelage.
//! Tout passe par le processeur graphique du Pi, dans une image que l'écran affiche ensuite.

mod formes;
mod modele;
mod scenes;

use ecran_cnc_coeur::gcode::Fichier;
use eframe::egui::TextureId;
use eframe::glow::{self, HasContext as _};
use eframe::Frame;
use glam::camera::rh::{proj::opengl as proj, view::look_at_mat4};
use glam::{Mat4, Quat, Vec3};
pub use scenes::Clip;
use scenes::{Motif, Scene};
use std::sync::Arc;
use std::time::{Duration, Instant};

const OMBRE: i32 = 1536;

const SOMMET: &str = "
in vec3 p; in vec3 n;
uniform mat4 monde, vue, soleil;
out vec3 vp, vn, vo; out vec4 vs;
void main(){ vec4 q=monde*vec4(p,1.); vp=q.xyz; vn=mat3(monde)*n; vo=p; vs=soleil*vec4(q.xyz+normalize(vn)*NORMALE,1.); gl_Position=vue*q; }";

const COULEUR: &str = "
in vec3 vp, vn, vo; in vec4 vs; out vec4 sortie;
uniform vec3 oeil, versSoleil, couleur; uniform vec2 metalRugueux; uniform int motif; uniform sampler2DShadow carte;
float ombre(){ vec3 q=vs.xyz*.5+.5; if(any(lessThan(q,vec3(0.)))||any(greaterThan(q,vec3(1.)))) return 1.;
  float s=0.; float e=1.4/TAILLE; for(int i=-1;i<=1;i++) for(int j=-1;j<=1;j++) s+=texture(carte,vec3(q.xy+vec2(i,j)*e,q.z)); return s/9.; }
float boite(vec3 d, vec3 c, float a, float r){ return smoothstep(cos(a+.15+r*.9),cos(max(a-.1-r*.4,0.)),dot(d,normalize(c))); }
vec3 studio(vec3 d, float r){
  vec3 c=mix(vec3(.16,.17,.19),vec3(.62,.67,.74),smoothstep(-.35-r,.65+r,d.y));
  c+=vec3(2.6,2.5,2.35)*boite(d,vec3(.1,1.,.25),.42,r)/(1.+2.*r);
  c+=vec3(1.5,1.6,1.8)*boite(d,vec3(-1.,.35,.45),.3,r)/(1.+2.*r);
  c+=vec3(1.3,1.2,1.05)*boite(d,vec3(1.,.25,.7),.22,r)/(1.+2.*r);
  return c; }
float h(vec2 p){ return fract(sin(dot(p,vec2(127.1,311.7)))*43758.5453); }
float bruit(vec2 p){ vec2 i=floor(p),f=fract(p); f=f*f*(3.-2.*f); return mix(mix(h(i),h(i+vec2(1,0)),f.x),mix(h(i+vec2(0,1)),h(i+vec2(1,1)),f.x),f.y); }
vec3 film(vec3 x){ return clamp((x*(2.51*x+.03))/(x*(2.43*x+.59)+.14),0.,1.); }
void main(){
  if(motif==3){ sortie=vec4(couleur,1.); return; }
  if(motif==4){ float a=(1.-ombre())*.42*smoothstep(620.,260.,length(vo.xz)); sortie=vec4(0.,0.,0.,a); return; }
  vec3 N=normalize(vn), V=normalize(oeil-vp), L=versSoleil; if(dot(N,V)<0.) N=-N;
  vec3 c=pow(couleur,vec3(2.2)); float m=metalRugueux.x, r=metalRugueux.y;
  if(motif==1){ float o=bruit(vec2(vo.x*.03+3.,vo.z*.32+vo.y*.5)); float v=.5+.5*sin((vo.z*.42+vo.y*.6+o*5.)*2.);
    c*=mix(.72,1.12,v*.6+.4*bruit(vec2(vo.x*.12,vo.z*3.+vo.y*3.))); r=.62+.15*v; }
  if(motif==2){ float b=bruit(vec2(vo.x*.05,vo.z*5.+vo.y*5.)); c*=.93+.1*b; r+=.1*(b-.5); }
  // vis-mère : filets le long de l'axe, celui que la normale ne suit jamais
  if(motif==5){ vec3 A=abs(N); float s=A.x<.0005?vo.x:(A.z<.0005?vo.z:vo.y); c*=.45+.75*smoothstep(-.5,.6,sin(s*2.1)); }
  vec3 F0=mix(vec3(.04),c,m), H=normalize(V+L); float nv=max(dot(N,V),.02), nl=max(dot(N,L),0.), nh=max(dot(N,H),0.), a=r*r, a2=a*a;
  float D=a2/(3.1416*pow(nh*nh*(a2-1.)+1.,2.)), k=(r+1.)*(r+1.)/8., G=1./((nl*(1.-k)+k)*(nv*(1.-k)+k)*4.);
  vec3 F=F0+(1.-F0)*pow(1.-max(dot(H,V),0.),5.), Fa=F0+(max(vec3(1.-r),F0)-F0)*pow(1.-nv,5.);
  float o=nl>0.?ombre():0.;
  vec3 direct=((1.-F)*(1.-m)*c/3.1416+min(D,60.)*G*F)*nl*o*vec3(3.6,3.4,3.1);
  float creux=mix(.62,1.,o)*mix(.7,1.,.5+.5*N.y);
  vec3 ambiant=(studio(N,1.)*c*(1.-m)*.62+studio(reflect(-V,N),r)*Fa*(1.-.35*r))*creux;
  sortie=vec4(pow(film((direct+ambiant)*.92),vec3(1./2.2)),1.);
}";
// Un ruban par segment, d'épaisseur constante à l'écran ; la position seule de la fraise change en cours d'usinage.
const TRAIT_S: &str = "
in vec3 a; in vec3 b; in float rang;
uniform mat4 vue; uniform vec2 taille, z; uniform float avance; out vec4 vc;
void main(){ vec4 p=vue*vec4(a,1.), q=vue*vec4(b,1.); vec2 d=(q.xy-p.xy)*taille; float l=length(d); d=l<1e-4?vec2(1.,0.):d/l;
  float bout=float(gl_VertexID/2), cote=float(gl_VertexID%2)*2.-1., e=rang<0.?2.6:(rang<=avance?1.5:1.1);
  vec4 r=mix(p,q,bout); r.xy+=(vec2(-d.y,d.x)*cote+d*(bout*2.-1.)*.5)*e/taille*2.; gl_Position=r;
  float clair=.6+.4*clamp((mix(a.z,b.z,bout)-z.x)/z.y,0.,1.);
  vc=rang<0.?vec4(1.,.72,.11,1.):rang<=avance?vec4(vec3(clair),1.):vec4(vec3(.45,.85,.72)*clair,.55); }";
const TRAIT_F: &str = "in vec4 vc; out vec4 sortie; void main(){ sortie=vec4(vc.rgb*vc.a,vc.a); }";

/// Le trajet d'un fichier, envoyé une seule fois au processeur graphique.
struct Trajet {
    /// `Fichier::id` du tracé envoyé.
    id: u64,
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    bornes: [Vec3; 2],
    n: i32,
}
struct Tampon {
    vao: glow::VertexArray,
    morceaux: Vec<(i32, i32)>,
}
struct Cible {
    taille: [i32; 2],
    fbo: glow::Framebuffer,
    net: glow::Framebuffer,
    egui: TextureId,
    dessin: Option<Cle>,
}
/// Ce qui est dessiné dans une cible : inutile de le refaire tant que rien ne change.
type Cle = (u8, Clip, u32, [i32; 4], u64);

/// La pièce du jumeau : sa hauteur restante, case par case.
pub struct PieceVue<'a> {
    /// Change quand la matière change.
    pub version: u64,
    /// Coin avant gauche, en mm depuis le Home.
    pub coin: [f32; 2],
    pub case: f32,
    pub nx: usize,
    pub ny: usize,
    pub hauteurs: &'a [f32],
}
/// Ce que montre la grande vue du jumeau numérique.
pub struct VueJumeau<'a> {
    /// Vraie position des axes, en mm depuis le Home.
    pub q: [f32; 3],
    /// Tour de la vue, hauteur de l'œil (en radians) et distance.
    pub angle: f32,
    pub pente: f32,
    pub recul: f32,
    /// Regarder la fraise plutôt que le milieu de la machine.
    pub sur_la_fraise: bool,
    pub cale: Option<f32>,
    pub pince: bool,
    pub tour: f32,
    pub piece: Option<PieceVue<'a>>,
}
struct PieceGl {
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    indices: i32,
    forme: (usize, usize),
    /// Version et coin envoyés au processeur graphique.
    vu: (u64, [f32; 2]),
    quand: Instant,
}

/// Une vue 3D prête à afficher : sa texture, et sa taille.
pub struct Atelier {
    gl: Arc<glow::Context>,
    prog: glow::Program,
    prog_ombre: glow::Program,
    prog_trait: glow::Program,
    carte: glow::Texture,
    fbo_ombre: glow::Framebuffer,
    scene: Option<(Clip, Scene, Tampon)>,
    trajet: Option<Trajet>,
    piece: Option<PieceGl>,
    /// Une par taille utilisée à l'écran (trois ou quatre), gardées jusqu'à la fin.
    cibles: Vec<Cible>,
}

/// Position de l'œil et projection.
fn camera(s: &Scene, angle: f32, format: f32) -> (Vec3, Mat4) {
    let oeil = s.vise + Quat::from_rotation_y(angle) * (s.oeil - s.vise);
    // la machine entière doit tenir en largeur
    let large = if matches!(s.clip, Clip::Machine | Clip::Home) { (LARGEUR_MACHINE / format).max(1.0) } else { 1.0 };
    let champ = 2.0 * (13f32.to_radians().tan() * large).atan();
    (oeil, proj::perspective(champ, format, 20.0, 4000.0) * look_at_mat4(oeil, s.vise, Vec3::Y))
}
/// Format de l'image en dessous duquel la vue de la machine s'élargit.
const LARGEUR_MACHINE: f32 = 1.3;

impl Atelier {
    pub fn new(gl: Arc<glow::Context>) -> Result<Self, String> {
        unsafe {
            let es = gl.get_parameter_string(glow::VERSION).contains("OpenGL ES");
            let entete = if es {
                "#version 300 es\nprecision highp float; precision highp int; precision highp sampler2DShadow;\n"
            } else {
                "#version 330\n"
            }
            .to_string();
            let sommet = SOMMET.replace("NORMALE", "0.7");
            let prog = programme(&gl, &entete, &sommet, &COULEUR.replace("TAILLE", &format!("{OMBRE}.")))?;
            let prog_ombre = programme(&gl, &entete, "in vec3 p; in vec3 n; uniform mat4 monde, soleil; void main(){ gl_Position=soleil*monde*vec4(p+n*0.,1.); }", "void main(){}")?;
            let prog_trait = programme(&gl, &entete, TRAIT_S, TRAIT_F)?;
            let carte = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(carte));
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::DEPTH_COMPONENT24 as i32,
                OMBRE,
                OMBRE,
                0,
                glow::DEPTH_COMPONENT,
                glow::UNSIGNED_INT,
                glow::PixelUnpackData::Slice(None),
            );
            for (k, v) in [
                (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
                (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_COMPARE_MODE, glow::COMPARE_REF_TO_TEXTURE),
                (glow::TEXTURE_COMPARE_FUNC, glow::LEQUAL),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
            }
            let fbo_ombre = gl.create_framebuffer()?;
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo_ombre));
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::DEPTH_ATTACHMENT, glow::TEXTURE_2D, Some(carte), 0);
            gl.draw_buffers(&[glow::NONE]);
            gl.read_buffer(glow::NONE);
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.bind_texture(glow::TEXTURE_2D, None);
            Ok(Atelier {
                gl,
                prog,
                prog_ombre,
                prog_trait,
                carte,
                fbo_ombre,
                scene: None,
                trajet: None,
                piece: None,
                cibles: vec![],
            })
        }
    }
    /// Dessine la scène et rend l'image à afficher.
    /// `machine` : position de chaque axe, de 0 à 1, pour `Clip::Machine`. `angle` : tour de la vue.
    pub fn scene(
        &mut self,
        f: &mut Frame,
        clip: Clip,
        k: f32,
        machine: [f32; 3],
        angle: f32,
        taille: [i32; 2],
    ) -> TextureId {
        let cle = (
            0,
            clip,
            k.to_bits(),
            [
                (machine[0] * 600.0) as i32,
                (machine[1] * 600.0) as i32,
                (machine[2] * 600.0) as i32,
                (angle * 5000.0) as i32,
            ],
            0,
        );
        let c = self.preparer(f, taille);
        if self.cibles[c].dessin == Some(cle) {
            return self.cibles[c].egui;
        }
        self.cibles[c].dessin = Some(cle);
        self.rendre(c, clip, taille, false, |s, format| {
            if clip == Clip::Machine {
                s.placer(machine);
            }
            s.animer(k);
            camera(s, angle, format)
        })
    }

    /// La machine du jumeau, à sa vraie position, avec sa pièce telle qu'elle est usinée.
    pub fn jumeau(&mut self, f: &mut Frame, v: &VueJumeau, taille: [i32; 2]) -> TextureId {
        let c = self.preparer(f, taille);
        self.cibles[c].dessin = None;
        if let Some(p) = &v.piece {
            unsafe { self.envoyer_piece(p) };
        }
        self.rendre(c, Clip::Jumeau, taille, v.piece.is_some(), |s, format| {
            s.placer_jumeau(v.q, v.cale, v.pince, v.tour);
            let vise = if v.sur_la_fraise {
                Vec3::new(modele::COURSES[0][0] + v.q[0], modele::BOUT + v.q[2] - 20.0, modele::AXE)
            } else {
                s.vise
            };
            let oeil =
                vise + v.recul * Vec3::new(v.pente.cos() * v.angle.sin(), v.pente.sin(), v.pente.cos() * v.angle.cos());
            (
                oeil,
                proj::perspective(26f32.to_radians() / format.min(1.0), format, 20.0, 6000.0)
                    * look_at_mat4(oeil, vise, Vec3::Y),
            )
        })
    }

    /// Met la scène en place avec `regler`, qui rend aussi l'œil et la projection, puis la dessine dans la cible `c`.
    fn rendre(
        &mut self,
        c: usize,
        clip: Clip,
        taille: [i32; 2],
        avec_piece: bool,
        regler: impl FnOnce(&mut Scene, f32) -> (Vec3, Mat4),
    ) -> TextureId {
        let gl = self.gl.clone();
        let format = taille[0] as f32 / taille[1] as f32;
        unsafe {
            if self.scene.as_ref().is_none_or(|s| s.0 != clip) {
                if let Some((_, _, t)) = self.scene.take() {
                    gl.delete_vertex_array(t.vao);
                }
                let s = Scene::nouvelle(clip);
                let t = envoyer(&gl, &s);
                self.scene = Some((clip, s, t));
            }
            let (_, s, tampon) = self.scene.as_mut().unwrap();
            let (oeil, vue) = regler(s, format);
            let piece = self.piece.as_ref().filter(|_| avec_piece).map(|p| (p.vao, p.indices, s.repere_table()));
            let monde: Vec<Option<Mat4>> = s.objets.iter().map(|o| s.monde(o.noeud)).collect();
            let e = s.etendue;
            let soleil = proj::orthographic(-e, e, -e, e, 1.0, e * 6.0)
                * look_at_mat4(s.vise + s.soleil * e * 3.0, s.vise, Vec3::Y);
            gl.bind_vertex_array(Some(tampon.vao));
            gl.enable(glow::DEPTH_TEST);
            gl.depth_func(glow::LEQUAL);
            gl.depth_mask(true);
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::BLEND);
            gl.disable(glow::CULL_FACE);

            // 1. ce que voit le soleil
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.fbo_ombre));
            gl.viewport(0, 0, OMBRE, OMBRE);
            gl.clear(glow::DEPTH_BUFFER_BIT);
            gl.use_program(Some(self.prog_ombre));
            gl.enable(glow::POLYGON_OFFSET_FILL);
            gl.polygon_offset(2.0, 4.0);
            mat(&gl, self.prog_ombre, "soleil", &soleil);
            for (o, w) in s.objets.iter().zip(&monde) {
                let (Some(w), true) = (w, !matches!(o.matiere.motif, Motif::Plat | Motif::Sol)) else { continue };
                mat(&gl, self.prog_ombre, "monde", w);
                dessiner(&gl, tampon.morceaux[o.forme]);
            }
            if let Some((vao, n, table)) = &piece {
                mat(&gl, self.prog_ombre, "monde", table);
                gl.bind_vertex_array(Some(*vao));
                dessiner(&gl, (0, *n));
                gl.bind_vertex_array(Some(tampon.vao));
            }
            gl.disable(glow::POLYGON_OFFSET_FILL);

            // 2. l'image
            let c = &self.cibles[c];
            debut(&gl, c);
            gl.use_program(Some(self.prog));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.carte));
            let u = |n: &str| gl.get_uniform_location(self.prog, n);
            gl.uniform_1_i32(u("carte").as_ref(), 0);
            mat(&gl, self.prog, "vue", &vue);
            mat(&gl, self.prog, "soleil", &soleil);
            gl.uniform_3_f32_slice(u("oeil").as_ref(), &oeil.to_array());
            gl.uniform_3_f32_slice(u("versSoleil").as_ref(), &s.soleil.to_array());
            let (couleur, mr, motif) = (u("couleur"), u("metalRugueux"), u("motif"));
            for (o, w) in s.objets.iter().zip(&monde) {
                let Some(w) = w else { continue };
                mat(&gl, self.prog, "monde", w);
                gl.uniform_3_f32_slice(couleur.as_ref(), &o.matiere.couleur);
                gl.uniform_2_f32(mr.as_ref(), o.matiere.metal, o.matiere.rugueux);
                gl.uniform_1_i32(motif.as_ref(), o.matiere.motif as i32);
                dessiner(&gl, tampon.morceaux[o.forme]);
            }
            if let Some((vao, n, table)) = &piece {
                let bois = scenes::BOIS;
                mat(&gl, self.prog, "monde", table);
                gl.uniform_3_f32_slice(couleur.as_ref(), &bois.couleur);
                gl.uniform_2_f32(mr.as_ref(), bois.metal, bois.rugueux);
                gl.uniform_1_i32(motif.as_ref(), bois.motif as i32);
                gl.bind_vertex_array(Some(*vao));
                dessiner(&gl, (0, *n));
            }
            gl.bind_texture(glow::TEXTURE_2D, None);
            fin(&gl, c);
            c.egui
        }
    }

    /// Envoie la pièce au processeur graphique : une nappe de points, un par coin de case, et ses quatre flancs.
    /// Pendant un usinage la matière change sans cesse : au plus douze envois par seconde.
    unsafe fn envoyer_piece(&mut self, p: &PieceVue) {
        let gl = self.gl.clone();
        let (nx, ny) = (p.nx, p.ny);
        if let Some(g) = &self.piece {
            if g.forme == (nx, ny) && (g.vu == (p.version, p.coin) || g.quand.elapsed() < Duration::from_millis(80)) {
                return;
            }
        }
        if self.piece.as_ref().is_some_and(|g| g.forme != (nx, ny)) {
            let g = self.piece.take().unwrap();
            gl.delete_vertex_array(g.vao);
            gl.delete_buffer(g.vbo);
        }
        // un point prend la hauteur de la case la plus basse qui le touche : les bords d'une passe restent nets
        let h = |i: usize, j: usize| {
            let (i0, j0) = (i.saturating_sub(1), j.saturating_sub(1));
            let (i1, j1) = (i.min(nx - 1), j.min(ny - 1));
            p.hauteurs[j0 * nx + i0]
                .min(p.hauteurs[j0 * nx + i1])
                .min(p.hauteurs[j1 * nx + i0])
                .min(p.hauteurs[j1 * nx + i1])
        };
        let [x0, z0] = scenes::sur_table(p.coin);
        let lieu = |i: usize, j: usize, y: f32| [x0 + i as f32 * p.case, modele::PLATEAU + y, z0 - j as f32 * p.case];
        let (lx, ly) = (nx + 1, ny + 1);
        let mut v: Vec<f32> = Vec::with_capacity((lx * ly + 4 * (lx + ly)) * 6);
        let hs: Vec<f32> = (0..ly).flat_map(|j| (0..lx).map(move |i| (i, j))).map(|(i, j)| h(i, j)).collect();
        for j in 0..ly {
            for i in 0..lx {
                let a = |i: usize, j: usize| hs[j.min(ny) * lx + i.min(nx)];
                let n = Vec3::new(
                    a(i.saturating_sub(1), j) - a(i + 1, j),
                    2.0 * p.case,
                    a(i, j + 1) - a(i, j.saturating_sub(1)),
                )
                .normalize();
                v.extend(lieu(i, j, hs[j * lx + i]));
                v.extend(n.to_array());
            }
        }
        // les flancs : un point en haut, un en bas, la normale vers l'extérieur
        let mut bords: Vec<(usize, usize, [f32; 3])> = vec![];
        bords.extend((0..lx).map(|i| (i, 0, [0.0, 0.0, 1.0])));
        bords.extend((0..ly).map(|j| (nx, j, [1.0, 0.0, 0.0])));
        bords.extend((0..lx).rev().map(|i| (i, ny, [0.0, 0.0, -1.0])));
        bords.extend((0..ly).rev().map(|j| (0, j, [-1.0, 0.0, 0.0])));
        for &(i, j, n) in &bords {
            for y in [hs[j * lx + i], 0.0] {
                v.extend(lieu(i, j, y));
                v.extend(n);
            }
        }
        if self.piece.is_none() {
            let mut f: Vec<u32> = Vec::with_capacity(nx * ny * 6 + bords.len() * 6);
            for j in 0..ny {
                for i in 0..nx {
                    let a = (j * lx + i) as u32;
                    let (b, c, d) = (a + 1, a + lx as u32, a + lx as u32 + 1);
                    f.extend([a, b, c, b, d, c]);
                }
            }
            let base = (lx * ly) as u32;
            for k in 0..bords.len() as u32 - 1 {
                // pas de face entre deux flancs : les coins se suivent sans se relier
                if bords[k as usize].2 != bords[k as usize + 1].2 {
                    continue;
                }
                let a = base + 2 * k;
                f.extend([a, a + 1, a + 2, a + 2, a + 1, a + 3]);
            }
            let vao = gl.create_vertex_array().unwrap();
            gl.bind_vertex_array(Some(vao));
            let (vbo, ebo) = (gl.create_buffer().unwrap(), gl.create_buffer().unwrap());
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, octets(&v), glow::DYNAMIC_DRAW);
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(ebo));
            gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, octets(&f), glow::STATIC_DRAW);
            for i in 0..2 {
                gl.enable_vertex_attrib_array(i);
                gl.vertex_attrib_pointer_f32(i, 3, glow::FLOAT, false, 24, i as i32 * 12);
            }
            gl.bind_vertex_array(None);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
            gl.delete_buffer(ebo);
            self.piece = Some(PieceGl {
                vao,
                vbo,
                indices: f.len() as i32,
                forme: (nx, ny),
                vu: (p.version, p.coin),
                quand: Instant::now(),
            });
            return;
        }
        let g = self.piece.as_mut().unwrap();
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(g.vbo));
        gl.buffer_sub_data_u8_slice(glow::ARRAY_BUFFER, 0, octets(&v));
        gl.bind_buffer(glow::ARRAY_BUFFER, None);
        (g.vu, g.quand) = ((p.version, p.coin), Instant::now());
    }

    /// Le trajet du fichier : fait en clair, à faire en foncé, fraise en jaune.
    pub fn trajet(
        &mut self,
        f: &Arc<Fichier>,
        avance: f32,
        fraise: Option<[f32; 3]>,
        taille: [i32; 2],
        image: &mut Frame,
    ) -> Option<TextureId> {
        let p = fraise.unwrap_or_default();
        // jamais l'adresse en mémoire : celle d'un fichier oublié est souvent redonnée au suivant
        let id = f.id;
        if f.trajet.is_empty() {
            return None;
        }
        let cle = (
            1,
            Clip::Machine,
            (avance * 1000.0) as u32,
            [(p[0] * 5.0) as i32, (p[1] * 5.0) as i32, (p[2] * 5.0) as i32, fraise.is_some() as i32],
            id,
        );
        let c = self.preparer(image, taille);
        if self.cibles[c].dessin == Some(cle) {
            return Some(self.cibles[c].egui);
        }
        self.cibles[c].dessin = Some(cle);
        let gl = self.gl.clone();
        unsafe {
            if self.trajet.as_ref().is_none_or(|t| t.id != id) {
                if let Some(t) = self.trajet.take() {
                    gl.delete_vertex_array(t.vao);
                    gl.delete_buffer(t.vbo);
                }
                let (mut a, mut b) = (Vec3::MAX, Vec3::MIN);
                let mut v = Vec::new();
                for s in f.trajet.iter().filter(|s| !s.rapide) {
                    v.extend(s.a.iter().chain(&s.b).copied().chain([s.rang]));
                    for p in [s.a, s.b] {
                        a = a.min(p.into());
                        b = b.max(p.into());
                    }
                }
                if v.is_empty() {
                    (a, b) = (Vec3::ZERO, Vec3::splat(10.0));
                }
                let n = v.len() as i32 / 7;
                v.extend([0.0; 21]); // la place de la fraise
                let vao = gl.create_vertex_array().unwrap();
                let vbo = gl.create_buffer().unwrap();
                gl.bind_vertex_array(Some(vao));
                gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
                gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, octets(&v), glow::STATIC_DRAW);
                for (i, n, d) in [(0, 3, 0), (1, 3, 12), (2, 1, 24)] {
                    gl.enable_vertex_attrib_array(i);
                    gl.vertex_attrib_pointer_f32(i, n, glow::FLOAT, false, 28, d);
                    gl.vertex_attrib_divisor(i, 1);
                }
                self.trajet = Some(Trajet { id, vao, vbo, bornes: [a, b], n });
            }
            let Trajet { vao, vbo, bornes: [a, b], n, .. } = *self.trajet.as_ref().unwrap();
            let c = &self.cibles[c];
            debut(&gl, c);
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::CULL_FACE);
            gl.disable(glow::SCISSOR_TEST);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            let centre = (a + b) / 2.0;
            let rayon = ((b - a).length() / 2.0).max(4.0);
            let vers = Vec3::new(-0.35, -0.9, 0.95).normalize();
            let format = taille[0] as f32 / taille[1] as f32;
            let (dx, dy) = if format > 1.0 { (rayon * format, rayon) } else { (rayon, rayon / format) };
            let vue = proj::orthographic(-dx, dx, -dy, dy, 0.1, rayon * 20.0)
                * look_at_mat4(centre + vers * rayon * 10.0, centre, Vec3::Z);
            gl.use_program(Some(self.prog_trait));
            mat(&gl, self.prog_trait, "vue", &vue);
            let u = |n: &str| gl.get_uniform_location(self.prog_trait, n);
            gl.uniform_2_f32(u("taille").as_ref(), taille[0] as f32, taille[1] as f32);
            gl.uniform_2_f32(u("z").as_ref(), a.z, (b.z - a.z).max(0.1));
            gl.uniform_1_f32(u("avance").as_ref(), avance);
            gl.bind_vertex_array(Some(vao));
            if let Some(p) = fraise {
                let p = Vec3::from(p);
                let t = rayon * 0.09;
                let mut v = Vec::new();
                for (q, s) in
                    [(p, p + Vec3::Z * t * 5.0), (p - Vec3::X * t, p + Vec3::X * t), (p - Vec3::Y * t, p + Vec3::Y * t)]
                {
                    v.extend([q.x, q.y, q.z, s.x, s.y, s.z, -1.0]);
                }
                gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
                gl.buffer_sub_data_u8_slice(glow::ARRAY_BUFFER, n * 28, octets(&v));
                gl.bind_buffer(glow::ARRAY_BUFFER, None);
            }
            gl.draw_arrays_instanced(glow::TRIANGLE_STRIP, 0, 4, if fraise.is_some() { n + 3 } else { n });
            fin(&gl, c);
            Some(c.egui)
        }
    }

    fn preparer(&mut self, f: &mut Frame, taille: [i32; 2]) -> usize {
        if let Some(i) = self.cibles.iter().position(|c| c.taille == taille) {
            return i;
        }
        let gl = &self.gl;
        unsafe {
            let [w, h] = taille;
            let n = gl.get_parameter_i32(glow::MAX_SAMPLES).min(4);
            let fbo = gl.create_framebuffer().unwrap();
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            for (format, place) in
                [(glow::RGBA8, glow::COLOR_ATTACHMENT0), (glow::DEPTH_COMPONENT24, glow::DEPTH_ATTACHMENT)]
            {
                let r = gl.create_renderbuffer().unwrap();
                gl.bind_renderbuffer(glow::RENDERBUFFER, Some(r));
                gl.renderbuffer_storage_multisample(glow::RENDERBUFFER, n, format, w, h);
                gl.framebuffer_renderbuffer(glow::FRAMEBUFFER, place, glow::RENDERBUFFER, Some(r));
            }
            gl.bind_renderbuffer(glow::RENDERBUFFER, None);
            let texture = gl.create_texture().unwrap();
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                w,
                h,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(None),
            );
            for (k, v) in [
                (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
                (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
            }
            gl.bind_texture(glow::TEXTURE_2D, None);
            let net = gl.create_framebuffer().unwrap();
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(net));
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(texture), 0);
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            self.cibles.push(Cible { taille, fbo, net, egui: f.register_native_glow_texture(texture), dessin: None });
        }
        self.cibles.len() - 1
    }
}

unsafe fn debut(gl: &glow::Context, c: &Cible) {
    gl.bind_framebuffer(glow::FRAMEBUFFER, Some(c.fbo));
    gl.viewport(0, 0, c.taille[0], c.taille[1]);
    gl.color_mask(true, true, true, true);
    gl.clear_color(0.0, 0.0, 0.0, 0.0);
    gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
}
unsafe fn fin(gl: &glow::Context, c: &Cible) {
    let [w, h] = c.taille;
    gl.disable(glow::DEPTH_TEST);
    gl.bind_vertex_array(None);
    gl.use_program(None);
    gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(c.fbo));
    gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(c.net));
    gl.blit_framebuffer(0, 0, w, h, 0, 0, w, h, glow::COLOR_BUFFER_BIT, glow::NEAREST);
    gl.bind_framebuffer(glow::FRAMEBUFFER, None);
}
unsafe fn dessiner(gl: &glow::Context, (debut, n): (i32, i32)) {
    gl.draw_elements(glow::TRIANGLES, n, glow::UNSIGNED_INT, debut * 4);
}
unsafe fn mat(gl: &glow::Context, p: glow::Program, nom: &str, m: &Mat4) {
    gl.uniform_matrix_4_f32_slice(gl.get_uniform_location(p, nom).as_ref(), false, &m.to_cols_array());
}
fn octets<T: Copy>(v: &[T]) -> &[u8] {
    // f32 et u32 seulement : tous leurs octets sont lisibles
    unsafe { std::slice::from_raw_parts(v.as_ptr().cast(), std::mem::size_of_val(v)) }
}
unsafe fn envoyer(gl: &glow::Context, s: &Scene) -> Tampon {
    let (mut v, mut f, mut morceaux) = (Vec::<f32>::new(), Vec::new(), Vec::new());
    for x in &s.formes {
        let base = (v.len() / 6) as u32;
        morceaux.push((f.len() as i32, x.faces.len() as i32));
        v.extend(&x.sommets);
        f.extend(x.faces.iter().map(|i| i + base));
    }
    let vao = gl.create_vertex_array().unwrap();
    gl.bind_vertex_array(Some(vao));
    let tampons = [gl.create_buffer().unwrap(), gl.create_buffer().unwrap()];
    gl.bind_buffer(glow::ARRAY_BUFFER, Some(tampons[0]));
    gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, octets(&v), glow::STATIC_DRAW);
    gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(tampons[1]));
    gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, octets(&f), glow::STATIC_DRAW);
    for i in 0..2 {
        gl.enable_vertex_attrib_array(i);
        gl.vertex_attrib_pointer_f32(i, 3, glow::FLOAT, false, 24, i as i32 * 12);
    }
    gl.bind_vertex_array(None);
    gl.bind_buffer(glow::ARRAY_BUFFER, None);
    // gardés en vie par le VAO, libérés avec lui
    for t in tampons {
        gl.delete_buffer(t);
    }
    Tampon { vao, morceaux }
}
unsafe fn programme(gl: &glow::Context, entete: &str, s: &str, f: &str) -> Result<glow::Program, String> {
    let p = gl.create_program()?;
    for (genre, source) in [(glow::VERTEX_SHADER, s), (glow::FRAGMENT_SHADER, f)] {
        let x = gl.create_shader(genre)?;
        gl.shader_source(x, &format!("{entete}{source}"));
        gl.compile_shader(x);
        if !gl.get_shader_compile_status(x) {
            return Err(gl.get_shader_info_log(x));
        }
        gl.attach_shader(p, x);
        gl.delete_shader(x);
    }
    for (i, n) in ["p", "n"].into_iter().enumerate() {
        gl.bind_attrib_location(p, i as u32, n);
    }
    if s == TRAIT_S {
        for (i, n) in ["a", "b", "rang"].into_iter().enumerate() {
            gl.bind_attrib_location(p, i as u32, n);
        }
    }
    gl.link_program(p);
    if gl.get_program_link_status(p) {
        Ok(p)
    } else {
        Err(gl.get_program_info_log(p))
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::trois_d::scenes::Motif;

    /// Aux huit coins de la course, sur chaque écran et pendant que la veille tourne, rien ne sort de l'image.
    #[test]
    fn machine_jamais_coupee() {
        for (nom, format, angles) in [
            ("accueil", 400.0 / 250.0, vec![0.0]),
            ("home", 282.0 / 334.0, vec![0.0]),
            ("veille", 440.0 / 430.0, vec![-0.5, -0.25, 0.0, 0.25, 0.5]),
        ] {
            let mut b = [f32::MAX, f32::MIN, f32::MAX, f32::MIN];
            let mut s = Scene::nouvelle(Clip::Machine);
            for coin in 0..8 {
                s.placer([0, 1, 2].map(|i| (coin >> i & 1) as f32));
                for a in &angles {
                    let vue = camera(&s, *a, format).1;
                    for o in s.objets.iter().filter(|o| o.matiere.motif != Motif::Sol) {
                        let m = vue * s.monde(o.noeud).unwrap();
                        for p in s.formes[o.forme].sommets.chunks(6) {
                            let v = m.project_point3(Vec3::new(p[0], p[1], p[2]));
                            b = [b[0].min(v.x), b[1].max(v.x), b[2].min(v.y), b[3].max(v.y)];
                        }
                    }
                }
            }
            println!("{nom} {b:.3?}");
            assert!(b.iter().all(|v| v.abs() < 0.99), "{nom} : {b:?}");
        }
    }
}
