//! Second écran de gSender, pour l'écran tactile de la CNC (800x480).
//! gSender est toujours prioritaire : cet écran se branche à côté, comme un client de plus.

mod trois_d;
mod ui;

use eframe::egui::ViewportBuilder;
use ui::bouton::{Bouton, TAILLE, TITRE};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let a = |n: &str| args.iter().any(|x| x == n);
    if a("--version") {
        return println!("{}", ecran_cnc_coeur::maj::VERSION);
    }
    let mut v = ViewportBuilder::default()
        .with_app_id("ecran-cnc")
        .with_title("Écran de la CNC")
        .with_inner_size([800.0, 480.0]);
    if a("--kiosque") {
        v = v.with_fullscreen(true).with_decorations(false);
    }
    let options = eframe::NativeOptions { viewport: v, ..Default::default() };
    if a("--bouton") {
        // même identifiant de fenêtre : le bureau l'envoie aussi sur le petit écran
        let viewport = ViewportBuilder::default()
            .with_app_id("ecran-cnc")
            .with_title(TITRE)
            .with_inner_size(TAILLE)
            .with_resizable(false)
            .with_decorations(false);
        let _ = eframe::run_native(
            "ecran-cnc-bouton",
            eframe::NativeOptions { viewport, ..Default::default() },
            Box::new(|cc| Ok(Box::new(Bouton::new(cc)))),
        );
        return; // bouton fermé autrement : lancer.sh rouvre l'écran
    }
    let r = eframe::run_native(
        "ecran-cnc",
        options,
        Box::new(move |cc| Ok(Box::new(ui::App::new(cc, a("--demo"), a("--kiosque"))))),
    );
    if let Err(e) = r {
        eprintln!("L’écran n’a pas pu s’ouvrir : {e}");
        std::process::exit(1);
    }
}
