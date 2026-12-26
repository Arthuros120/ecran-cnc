//! Second écran de gSender, pour l'écran tactile de la CNC (800x480).
//! gSender est toujours prioritaire : cet écran se branche à côté, comme un client de plus.

mod trois_d;
mod ui;

use ecran_cnc_coeur::jumeau;
use eframe::egui::ViewportBuilder;
use std::sync::{Arc, Mutex};
use ui::bouton::{Bouton, TAILLE, TITRE};
use ui::icone;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let a = |n: &str| args.iter().any(|x| x == n);
    if a("--version") {
        return println!("{}", ecran_cnc_coeur::maj::VERSION);
    }
    // Le jumeau numérique : une fausse CNC dans ce programme. Ses données vivent dans leur propre dossier, pour
    // que rien de ce qui s'y passe (réglages provisoires, configurations) ne soit un jour rejoué sur la vraie.
    let jumeau = a("--jumeau").then(|| {
        let d = jumeau::dossier();
        if let Err(e) = jumeau::preparer(&d) {
            eprintln!("Le dossier du jumeau ({}) n’a pas pu être préparé : {e}", d.display());
        }
        std::env::set_var("PARAMETRES_ECRAN_CNC", jumeau::parametres(&d));
        std::env::set_var("CONFIGS_CNC", jumeau::configurations(&d));
        Arc::new(Mutex::new(jumeau::Jumeau::neuf(Some(d))))
    });
    let titre = if jumeau.is_some() { "Jumeau · l’écran" } else { "Écran CNC" };
    // le Dock d'un Mac n'a qu'une icône par programme : en jumeau, c'est celle du jumeau
    let icone = if jumeau.is_some() && cfg!(target_os = "macos") { icone::jumeau() } else { icone::ecran() };
    let mut v = ViewportBuilder::default()
        .with_app_id(icone::APP)
        .with_title(titre)
        .with_icon(icone)
        .with_inner_size([800.0, 480.0])
        // la fenêtre du jumeau partage l'échelle de celle-ci
        .with_resizable(jumeau.is_none());
    if a("--kiosque") {
        v = v.with_fullscreen(true).with_decorations(false);
    }
    let options = eframe::NativeOptions { viewport: v, ..Default::default() };
    if a("--bouton") {
        // même identifiant de fenêtre : le bureau l'envoie aussi sur le petit écran
        let viewport = ViewportBuilder::default()
            .with_app_id(icone::APP)
            .with_title(TITRE)
            .with_icon(icone::ecran())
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
    if jumeau.is_none() && !a("--demo") {
        icone::poser_sur_le_bureau();
    }
    let r = eframe::run_native(
        "ecran-cnc",
        options,
        Box::new(move |cc| Ok(Box::new(ui::App::new(cc, a("--demo"), a("--kiosque"), jumeau)))),
    );
    if let Err(e) = r {
        eprintln!("L’écran n’a pas pu s’ouvrir : {e}");
        std::process::exit(1);
    }
}
