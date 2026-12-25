//! Second écran de gSender, pour l'écran tactile de la CNC (800x480).
//! gSender est toujours prioritaire : cet écran se branche à côté, comme un client de plus.

mod configs;
mod demo;
mod etat;
mod gcode;
mod gsender;
mod maj;
mod reglages;
mod trois_d;
mod ui;

use eframe::egui::ViewportBuilder;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let a = |n: &str| args.iter().any(|x| x == n);
    if a("--version") {
        return println!("{}", maj::VERSION);
    }
    let mut v = ViewportBuilder::default().with_app_id("ecran-cnc").with_title("Écran de la CNC").with_inner_size([800.0, 480.0]);
    if a("--kiosque") {
        v = v.with_fullscreen(true).with_decorations(false);
    }
    let options = eframe::NativeOptions { viewport: v, ..Default::default() };
    let r = eframe::run_native("ecran-cnc", options, Box::new(move |cc| Ok(Box::new(ui::App::new(cc, a("--demo"), a("--kiosque"))))));
    if let Err(e) = r {
        eprintln!("L’écran n’a pas pu s’ouvrir : {e}");
        std::process::exit(1);
    }
}
