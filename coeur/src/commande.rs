//! Tout ce que l'interface peut demander au cœur.

use crate::fichiers::Apercu;
use std::sync::Arc;

/// Une demande de l'interface. Le cœur revérifie toujours qu'elle est permise (machine au repos, Home fait,
/// course suffisante…) : un bouton resté actif par erreur ne suffit pas à faire bouger la machine.
#[derive(Clone)]
pub enum Commande {
    // ---------- connexion ----------
    /// Demande à gSender ce qui est branché ; la réponse arrive dans `Etat::peripheriques`.
    ListerPeripheriques,
    /// Comme le bouton Connect de gSender, sur ce port. Ne fait bouger aucun axe.
    Connecter(String),

    // ---------- préparation ----------
    Home,
    /// Reprendre la préparation à une étape déjà faite (1 à 5).
    RevenirEtape(u8),
    /// « C'est fait » : passer à l'étape suivante.
    EtapeSuivante,
    /// Le zéro X et Y de la pièce est ici.
    ZeroXY,
    Palper,
    /// Même fraise et même épaisseur de pièce : le palpage d'avant reste bon, la préparation est finie.
    GarderPalpage,
    /// La fraise ou la pièce a changé : le palpage d'avant ne compte plus.
    RefairePalpage,
    /// Après une pièce terminée : on garde le Home, le reste est à refaire.
    PieceSuivante,

    // ---------- déplacements ----------
    /// Un pas relatif en mm, sur X, Y et Z.
    Deplacer([f64; 3]),
    /// Arrête un déplacement ou un trajet lancé d'ici, sans alarme ni position perdue.
    ArreterDeplacement,
    FraiseEnHaut,
    /// La fraise monte, puis va au-dessus du zéro X et Y de la pièce.
    AllerAuZero,
    /// Le tour de la zone à usiner, fraise tout en haut.
    Contour,

    // ---------- usinage ----------
    /// Donne le fichier à gSender. Ne démarre rien.
    Charger(Arc<Apercu>),
    Demarrer,
    Pause,
    Reprendre,
    /// Termine un mouvement resté en pause (« cycle start »).
    Continuer,
    /// Freine jusqu'à l'arrêt complet, puis arrête l'usinage.
    Arreter,
    /// Remise à zéro de la carte : arrête un Home ou un palpage. La position est perdue.
    Couper,

    // ---------- limites de course ----------
    Calibrer {
        axe: usize,
        a_l_oeil: bool,
    },
    /// Coche ou décoche « j'ai vérifié ».
    CocherVerification,
    Mesurer,
    /// Un pas à la main vers le bout de l'axe, en mm (négatif : reculer).
    AvancerALOeil(f64),
    /// « C'est le bout », dit par l'utilisateur.
    AuBout,
    /// Change la limite proposée, en mm.
    AjusterLimite(f64),
    /// Écrit la limite dans la carte, après relecture.
    EnregistrerLimite,
    AbandonnerCalibrage,

    // ---------- avis ----------
    /// Affiche un message quelques secondes.
    Dire(String),
    EffacerAvis,
}
