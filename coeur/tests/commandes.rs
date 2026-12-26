//! Les règles de sécurité du cœur, essayées de bout en bout sans écran ni machine :
//! l'essai joue le rôle de gSender, envoie des événements et regarde ce que le cœur ose demander.

use ecran_cnc_coeur::{Coeur, Commande, Prise, Reveil};
use serde_json::{json, Value};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

/// Un cœur branché sur un faux gSender que l'essai tient en main, CNC connectée sur le port « essai ».
fn banc() -> (Coeur, Prise) {
    let (vers, depuis) = channel();
    let coeur = Coeur::simule(Reveil::aucun(), move |prise| vers.send(prise).unwrap());
    let prise = depuis.recv().unwrap();
    {
        let mut e = prise.etat();
        (e.lien, e.port) = (true, Some("essai".into()));
    }
    prise.emettre(
        "controller:settings",
        &[json!("Grbl"), json!({"settings": {"$20": "1", "$22": "1", "$130": "295", "$131": "166", "$132": "72"}})],
    );
    (coeur, prise)
}
fn machine(prise: &Prise, etat: &str, z: f64) {
    let xyz = |x: f64, y: f64, z: f64| json!({"x": x, "y": y, "z": z});
    prise.emettre("controller:state", &[json!("Grbl"), json!({"status": {"activeState": etat, "subState": 0, "mpos": xyz(100.0, -80.0, z), "wpos": xyz(0.0, 0.0, z + 60.0), "wco": xyz(100.0, -80.0, -60.0)}})]);
}
/// Machine au repos, Home fait, fichier chargé, préparation finie.
fn prete() -> (Coeur, Prise) {
    let (coeur, prise) = banc();
    machine(&prise, "Idle", -20.0);
    prise.emettre("homing:has-homed", &[json!(true)]);
    prise.emettre(
        "file:load",
        &[json!("G90\nG0 X0 Y0 Z5\nG1 Z-2\nG1 X40\nG1 Y30\nG1 X0\nG1 Y0"), json!(7), json!("piece.nc")],
    );
    prise.etat().fait = 6;
    (coeur, prise)
}
/// Le nom et les arguments de la prochaine commande envoyée à la carte, si elle arrive à temps.
fn commande(prise: &Prise, ms: u64) -> Option<Vec<Value>> {
    let fin = Instant::now() + Duration::from_millis(ms);
    loop {
        if let Some(Value::Array(v)) = prise.recevoir() {
            assert_eq!(v[0], "command", "{v:?}");
            assert_eq!(v[1], "essai");
            return Some(v[2..].to_vec());
        }
        if Instant::now() > fin {
            return None;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}
fn rien(prise: &Prise) {
    let c = commande(prise, 250);
    assert!(c.is_none(), "rien ne devait partir, et pourtant : {c:?}");
}
fn avis(coeur: &Coeur) -> String {
    coeur.etat().avis.map(|a| a.0).unwrap_or_default()
}

#[test]
fn demarrer_seulement_quand_tout_est_pret() {
    let (coeur, prise) = prete();
    // préparation pas finie
    prise.etat().fait = 5;
    coeur.executer(Commande::Demarrer);
    rien(&prise);
    // fichier plus profond que la course restante : il reste 12 mm sous le zéro, le fichier en demande 20
    prise.etat().fait = 6;
    prise.emettre("file:load", &[json!("G90\nG0 X0 Y0 Z5\nG1 Z-20"), json!(3), json!("profond.nc")]);
    prise.etat().fait = 6;
    assert_eq!(coeur.etat().empechement(), Some("Fichier trop profond"));
    coeur.executer(Commande::Demarrer);
    rien(&prise);
    // fichier plus large que la course : zéro pièce à X 100, course de 295 mm, le fichier va jusqu'à X 250
    prise.emettre("file:load", &[json!("G90\nG0 X0 Y0 Z5\nG1 Z-1\nG1 X250\nG1 Y10"), json!(5), json!("large.nc")]);
    prise.etat().fait = 6;
    assert_eq!(coeur.etat().empechement(), Some("Fichier trop large"));
    coeur.executer(Commande::Demarrer);
    rien(&prise);
    // la machine bouge
    prise.emettre("file:load", &[json!("G90\nG0 X0 Y0 Z5\nG1 Z-2"), json!(3), json!("piece.nc")]);
    prise.etat().fait = 6;
    machine(&prise, "Jog", -20.0);
    coeur.executer(Commande::Demarrer);
    rien(&prise);
    // tout est bon
    machine(&prise, "Idle", -20.0);
    coeur.executer(Commande::Demarrer);
    assert_eq!(commande(&prise, 500).unwrap(), [json!("gcode:start")]);
    prise.emettre("workflow:state", &[json!("running")]);
}

#[test]
fn rien_ne_bouge_pendant_un_usinage() {
    let (coeur, prise) = prete();
    prise.emettre("workflow:state", &[json!("running")]);
    machine(&prise, "Run", -62.0);
    for c in [
        Commande::Home,
        Commande::Reprendre,
        Commande::Continuer,
        Commande::Deplacer([1.0, 0.0, 0.0]),
        Commande::ZeroXY,
        Commande::Palper,
        Commande::FraiseEnHaut,
        Commande::AllerAuZero,
        Commande::Contour,
        Commande::Demarrer,
        Commande::Calibrer { axe: 0, a_l_oeil: true },
    ] {
        coeur.executer(c);
    }
    rien(&prise);
    assert_eq!(avis(&coeur), "La machine est occupée.");
    assert!(coeur.etat().calibrage.is_none() && !coeur.etat().trajet);
}

#[test]
fn trajets_seulement_apres_le_home() {
    let (coeur, prise) = banc();
    machine(&prise, "Idle", -20.0);
    for c in [
        Commande::FraiseEnHaut,
        Commande::AllerAuZero,
        Commande::Contour,
        Commande::Calibrer { axe: 2, a_l_oeil: false },
    ] {
        coeur.executer(c);
    }
    rien(&prise);
    // un déplacement à la main reste permis : c'est lui qui dégage la machine avant le Home
    coeur.executer(Commande::Deplacer([0.0, 0.0, 1.0]));
    assert_eq!(commande(&prise, 500).unwrap(), [json!("gcode"), json!("$J=G21G91Z1F100")]);
}

#[test]
fn palper_demande_un_contact_essaye() {
    let (coeur, prise) = prete();
    prise.etat().fait = 4;
    coeur.executer(Commande::Palper);
    rien(&prise);
    // le contact se ferme puis s'ouvre : l'essai est fait
    for ferme in [true, false] {
        prise.emettre(
            "controller:state",
            &[json!("Grbl"), json!({"status": {"activeState": "Idle", "probeActive": ferme}})],
        );
    }
    assert_eq!(coeur.etat().essai_contact, 2);
    coeur.executer(Commande::Palper);
    let c = commande(&prise, 500).unwrap();
    let lignes: Vec<&str> = c[1].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    // jamais plus bas que la course : il reste 52 mm sous la fraise, la descente est de 15 mm au plus
    assert_eq!(lignes[1], "G38.2 Z-15.00 F100");
    assert!(lignes.contains(&"G10 L20 P0 Z1.6"));
    assert_eq!(lignes[3], "G38.2 Z-3 F40");
    // une autre cale et d'autres vitesses, réglées dans parametres.json
    let (coeur, prise) = prete();
    coeur.regler(ecran_cnc_coeur::reglages::Mesures::lire(
        &json!({"cale": 15, "descente_palpage": 25, "vitesse_palpage": 80, "vitesse_palpage_lente": 20}),
    ));
    (prise.etat().fait, prise.etat().essai_contact) = (4, 2);
    coeur.executer(Commande::Palper);
    let c = commande(&prise, 500).unwrap();
    let lignes: Vec<&str> = c[1].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    assert_eq!((lignes[1], lignes[3], lignes[5]), ("G38.2 Z-25.00 F80", "G38.2 Z-3 F20", "G10 L20 P0 Z15"));
    // tout en bas, plus assez de course : refusé
    let (coeur, prise) = prete();
    (prise.etat().fait, prise.etat().essai_contact) = (4, 2);
    machine(&prise, "Idle", -71.0);
    coeur.executer(Commande::Palper);
    rien(&prise);
    assert!(avis(&coeur).contains("trop bas"));
}

#[test]
fn contour_refuse_hors_course() {
    let (coeur, prise) = prete();
    // zéro pièce à X 100 : un fichier large de 250 mm sortirait de la course de 295 mm
    prise.emettre(
        "file:load",
        &[json!("G90\nG0 X0 Y0 Z5\nG1 Z-1\nG1 X250\nG1 Y10\nG1 X0"), json!(6), json!("large.nc")],
    );
    prise.etat().fait = 6;
    coeur.executer(Commande::Contour);
    rien(&prise);
    assert!(avis(&coeur).contains("sort de la course"));
    assert!(!coeur.etat().trajet);
}

#[test]
fn arreter_freine_avant_de_couper() {
    let (coeur, prise) = prete();
    prise.emettre("workflow:state", &[json!("running")]);
    machine(&prise, "Run", -62.0);
    coeur.executer(Commande::Arreter);
    assert_eq!(commande(&prise, 500).unwrap(), [json!("gcode:pause")]);
    assert!(coeur.etat().stop_en_cours);
    // un second appui ne relance rien
    coeur.executer(Commande::Arreter);
    // tant que la machine roule encore, l'arrêt n'est pas envoyé : la position serait perdue
    rien(&prise);
    machine(&prise, "Hold", -62.0);
    assert_eq!(commande(&prise, 1000).unwrap(), [json!("gcode:stop"), json!({"force": true})]);
    prise.emettre("workflow:state", &[json!("idle")]);
    let fin = Instant::now() + Duration::from_secs(2);
    while coeur.etat().stop_en_cours && Instant::now() < fin {
        std::thread::sleep(Duration::from_millis(20));
    }
    // un usinage arrêté en route : tout est à refaire depuis le Home
    let e = coeur.etat();
    assert!(!e.stop_en_cours && e.arret && e.home && e.fait == 3);
}

#[test]
fn pause_et_reprise_a_leur_moment() {
    let (coeur, prise) = prete();
    // rien à mettre en pause, rien à reprendre
    coeur.executer(Commande::Pause);
    coeur.executer(Commande::Reprendre);
    coeur.executer(Commande::Continuer);
    rien(&prise);
    prise.emettre("workflow:state", &[json!("running")]);
    coeur.executer(Commande::Pause);
    assert_eq!(commande(&prise, 500).unwrap(), [json!("gcode:pause")]);
    prise.emettre("workflow:state", &[json!("paused")]);
    coeur.executer(Commande::Reprendre);
    assert_eq!(commande(&prise, 500).unwrap(), [json!("gcode:resume")]);
}

#[test]
fn home_depuis_le_repos_ou_une_alarme() {
    let (coeur, prise) = banc();
    machine(&prise, "Idle", -20.0);
    coeur.executer(Commande::Home);
    assert_eq!(commande(&prise, 500).unwrap(), [json!("homing")]);
    // depuis une alarme : la carte est d'abord débloquée
    let (coeur, prise) = banc();
    prise.emettre("controller:state", &[json!("Grbl"), json!({"status": {"activeState": "Alarm", "alarmCode": 1}})]);
    coeur.executer(Commande::Home);
    assert_eq!(commande(&prise, 500).unwrap(), [json!("reset")]);
    assert_eq!(commande(&prise, 3000).unwrap(), [json!("homing")]);
    // carte redémarrée en plein usinage (arrêt d'urgence) : gSender croit toujours envoyer le fichier.
    // Il est arrêté d'abord, sinon il reprendrait au milieu du fichier après le Home.
    let (coeur, prise) = prete();
    prise.emettre("workflow:state", &[json!("running")]);
    prise.emettre(
        "controller:state",
        &[json!("Grbl"), json!({"status": {"activeState": "Alarm", "alarmCode": "Homing"}})],
    );
    assert!(coeur.etat().usine() && coeur.etat().alarme.as_deref() == Some("Homing"));
    coeur.executer(Commande::Home);
    assert_eq!(commande(&prise, 500).unwrap(), [json!("reset")]);
    prise.emettre("workflow:state", &[json!("idle")]);
    assert_eq!(commande(&prise, 3000).unwrap(), [json!("homing")]);
    // pendant un déplacement : refusé
    let (coeur, prise) = banc();
    machine(&prise, "Jog", -20.0);
    coeur.executer(Commande::Home);
    rien(&prise);
}

#[test]
fn sans_cnc_connectee_rien_ne_part() {
    let (coeur, prise) = prete();
    prise.emettre("serialport:close", &[]);
    prise.etat().port = None;
    for c in [
        Commande::Home,
        Commande::Deplacer([1.0, 0.0, 0.0]),
        Commande::Demarrer,
        Commande::Arreter,
        Commande::Couper,
        Commande::Pause,
    ] {
        coeur.executer(c);
    }
    std::thread::sleep(Duration::from_millis(300));
    assert!(prise.recevoir().is_none());
}

#[test]
fn un_fichier_ne_se_charge_pas_machine_occupee() {
    let d = std::env::temp_dir().join(format!("ecran-cnc-commandes-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("a.nc"), "G90\nG0 X0 Y0 Z5\nG1 Z-1\nG1 X9").unwrap();
    let entree = ecran_cnc_coeur::fichiers::lister(std::slice::from_ref(&d)).remove(0);
    let apercu = std::sync::Arc::new(ecran_cnc_coeur::fichiers::lire(&entree).unwrap());
    let (coeur, prise) = prete();
    machine(&prise, "Jog", -20.0);
    coeur.executer(Commande::Charger(apercu.clone()));
    std::thread::sleep(Duration::from_millis(300));
    assert!(prise.recevoir().is_none());
    assert_eq!(avis(&coeur), "La machine est occupée.");
    // au repos : le fichier part vers la machine simulée, qui répond comme gSender
    machine(&prise, "Idle", -20.0);
    coeur.executer(Commande::Charger(apercu));
    let fin = Instant::now() + Duration::from_secs(2);
    let trame = loop {
        match prise.recevoir() {
            Some(t) => break t,
            None if Instant::now() > fin => panic!("le fichier n'est pas parti"),
            None => std::thread::sleep(Duration::from_millis(10)),
        }
    };
    assert_eq!((&trame[0], &trame[1]), (&json!("ecran:fichier"), &json!("a.nc")));
    prise.emettre("file:load", &[trame[2].clone(), json!(4), trame[1].clone()]);
    let e = coeur.etat();
    assert!(e.fichier.as_deref() == Some("a.nc") && e.contenu.zmin == Some(-1.0));
    // autre fichier, autre fraise : le palpage est à refaire
    assert_eq!(e.fait, 3);
    std::fs::remove_dir_all(&d).unwrap();
}
