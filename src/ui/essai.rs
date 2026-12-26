//! Pilotage par l'entrée standard pour les essais automatiques. Sans la fonction `essai`, tout est vide.
//! Commandes : `liste`, `tap <bouton>`, `tenir <bouton> <ms>`. Sortie : `titre <texte>`, `ok`, `absent`.

#[cfg(not(feature = "essai"))]
mod vide {
    use eframe::egui;
    pub fn titre(_: &str) {}
    pub fn bouton(_: &str, _: egui::Rect, _: bool) {}
    pub fn demarrer(_: &egui::Context) {}
    pub fn entrees(_: &mut egui::RawInput) {}
}
#[cfg(not(feature = "essai"))]
pub use vide::*;

#[cfg(feature = "essai")]
mod plein {
    use eframe::egui::{self, Event, Modifiers, PointerButton, Pos2, Rect};
    use std::collections::HashMap;
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    type Boutons = Option<HashMap<String, (Rect, bool, Instant)>>;
    static BOUTONS: Mutex<Boutons> = Mutex::new(None);
    static TITRE: Mutex<String> = Mutex::new(String::new());
    static FILE: Mutex<Vec<Event>> = Mutex::new(Vec::new());

    pub fn titre(t: &str) {
        let mut a = TITRE.lock().unwrap();
        if *a != t {
            println!("titre {t}");
            *a = t.into();
        }
    }
    pub fn bouton(id: &str, r: Rect, actif: bool) {
        BOUTONS.lock().unwrap().get_or_insert_default().insert(id.into(), (r, actif, Instant::now()));
    }
    fn souris(p: Pos2, pressed: bool) -> Vec<Event> {
        vec![
            Event::PointerMoved(p),
            Event::PointerButton { pos: p, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE },
        ]
    }
    pub fn entrees(i: &mut egui::RawInput) {
        i.events.append(&mut FILE.lock().unwrap());
    }
    pub fn demarrer(ctx: &egui::Context) {
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            for l in std::io::stdin().lines().map_while(Result::ok) {
                let (quoi, reste) = l.split_once(' ').unwrap_or((&l, ""));
                if quoi == "liste" {
                    let recent = Instant::now() - Duration::from_millis(5500);
                    let b = BOUTONS.lock().unwrap();
                    let b: Vec<_> = b
                        .iter()
                        .flatten()
                        .filter(|b| b.1 .2 > recent)
                        .map(|(n, (r, actif, t))| {
                            serde_json::json!([
                                n,
                                r.min.x,
                                r.min.y,
                                r.width(),
                                r.height(),
                                actif,
                                t.elapsed().as_millis() as u64
                            ])
                        })
                        .collect();
                    println!("liste {}", serde_json::json!(b));
                    continue;
                }
                let (id, ms) = match quoi {
                    "tenir" => reste.rsplit_once(' ').map_or((reste, 950), |(a, b)| (a, b.parse().unwrap_or(950))),
                    _ => (reste, 60),
                };
                ctx.request_repaint();
                std::thread::sleep(Duration::from_millis(120));
                let avant = Instant::now() - Duration::from_secs(2);
                let q =
                    BOUTONS.lock().unwrap().as_ref().and_then(|b| b.get(id).copied()).filter(|b| b.1 && b.2 > avant);
                let Some((r, ..)) = q else {
                    println!("absent {id}");
                    continue;
                };
                let p = r.center();
                if quoi == "eclair" {
                    let mut f = souris(p, true);
                    f.extend(souris(p, false));
                    f.push(Event::PointerGone);
                    FILE.lock().unwrap().extend(f);
                    ctx.request_repaint();
                    std::thread::sleep(Duration::from_millis(100));
                    println!("ok {id}");
                    continue;
                }
                FILE.lock().unwrap().extend(souris(p, true));
                ctx.request_repaint();
                std::thread::sleep(Duration::from_millis(ms));
                let mut f = souris(p, false);
                f.push(Event::PointerGone);
                FILE.lock().unwrap().extend(f);
                ctx.request_repaint();
                std::thread::sleep(Duration::from_millis(80));
                println!("ok {id}");
            }
        });
    }
}
#[cfg(feature = "essai")]
pub use plein::*;
