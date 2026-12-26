<img src="site/identite/logo.svg" alt="" width="96" align="right">

# Écran CNC

Un second écran pour [gSender](https://github.com/Sienci-Labs/gsender) : un écran tactile de 800 x 480 posé à côté, pour une petite CNC GRBL.

**[Le site et les guides](https://arthuros120.github.io/ecran-cnc/)** : comment ça marche, préparer le Raspberry Pi, installer gSender puis l'écran, usiner une pièce.

> **C'est un prototype.** Il n'a servi que sur une seule vraie machine, une LUNYEE 3018 Pro Ultra, et ses dernières versions
> n'ont été essayées qu'en simulation. Fourni sans garantie : gardez la main sur l'arrêt d'urgence.
> Le détail est dans [Sécurité et limites](https://arthuros120.github.io/ecran-cnc/securite.html).

![L'accueil de l'écran : la machine en 3D, sa position et un gros bouton « Préparer l'usinage ».](site/images/seance/accueil.webp)

Écrit en Rust avec [egui](https://github.com/emilk/egui), pour un Raspberry Pi 4.

gSender garde toujours la main. Cet écran se branche à côté, comme un client de plus : il ne ferme jamais
la connexion de la CNC et ne change aucun réglage, sauf une limite de course mesurée et validée sur l'écran. Il l'ouvre seulement quand on touche la CNC dans la liste. Il charge un fichier seulement quand on le choisit, et ne démarre rien avec.

- **Préparation guidée** : Home, pièce, zéro X et Y, fraise, test du contact, palpage du Z, retrait de la cale.
  Démarrer reste bloqué tant que tout n'est pas fait, ou si le fichier descend plus bas ou va plus loin que la machine.
  Après un arrêt ou une pièce finie, le Home, le zéro et le palpage encore bons sont gardés ; le fichier se change sans quitter la préparation.
- **Usinage** : avancement, trajet en 3D, pause et arrêt sans perte de position.
- **Connexion** : si aucune CNC n'est connectée dans gSender, liste ce qui est branché en USB et connecte celle qu'on touche.
- **Fichiers** : liste des G-code du dossier personnel du Pi, les plus récents d'abord, avec aperçu du tracé avant de charger.
- **Fonctions rapides** : roue de déplacement à 8 directions, fraise en haut, aller au zéro X et Y de la pièce (la fraise monte d'abord), avec Stop en route.
- **Voir le contour** : avant de démarrer, la fraise, tout en haut, fait le tour de la zone à usiner (arcs compris), sans s'arrêter en chemin. Refusé si le tour sort de la course de la machine. Stop en route.
- **Limites de la machine** : mesure la course X, Y et Z avec le capteur de fin de course (essayé d'abord au doigt) ou à la main, puis propose la limite `$130`, `$131` ou `$132` avec 2 mm de marge. Les réglages changés pendant la mesure sont gardés dans `~/.config/ecran-cnc/calibrage-en-cours.json` et remis tout seuls si elle est interrompue.
- **Téléphone et tablette** : un QR code ouvre gSender.
- **Configurations** : versions numérotées des réglages, au format « Import » de gSender.
- **Journal de bord** (dans Paramètres) : connexions, coupures, alarmes et usinages, datés ; un QR code l'ouvre en texte sur un téléphone, le temps que l'écran du journal est affiché.
- **Quitter vers le bureau** (dans Paramètres) : rend le petit écran au Raspberry Pi ; un bouton « Ouvrir l'écran CNC » y reste pour revenir.
- **Écran de démarrage** : une fraise taille l'enseigne « Hamelin Engineering ». Un appui le passe.
- **Veille**, **paramètres** et **mises à jour automatiques**.

Les boutons qui font bouger la machine se maintiennent 0,8 s. L'arrêt d'urgence de la machine reste la seule vraie sécurité.

## Essayer sans machine

Deux façons, sur n'importe quel ordinateur (Linux, macOS) avec [Rust](https://rustup.rs) :

```
cargo run --release -- --jumeau    # le jumeau numérique : une fausse CNC complète, en 3D
cargo run --release -- --demo      # une démonstration plus simple, sur l'écran seul
```

Le **jumeau numérique** ouvre l'écran et, à côté, une fausse machine qui réagit comme la vraie : carte GRBL simulée,
capteurs, cale et pince de palpage, pièce de bois qui se creuse, arrêt d'urgence, câble USB. Il ne peut pas
atteindre une vraie CNC (ni réseau ni port série) et garde ses données à part, dans `~/jumeau-cnc`.
Voir [docs/JUMEAU.md](docs/JUMEAU.md).

## Installer sur le Pi

Dans un terminal du bureau du Pi, CNC au repos :

```
curl -fsSL https://github.com/Arthuros120/ecran-cnc/releases/latest/download/installation.tar.gz | tar xz
sh installation/installer.sh
```

Ce qu'il faut avant (Raspberry Pi OS, gSender, capteurs de fin de course, palpeur), ce que l'installation change
et comment l'enlever : [docs/INSTALLATION.md](docs/INSTALLATION.md).

## Réglages

Sans réglage, l'écran marche comme sur la machine pour laquelle il a été fait. Le reste se change dans
`~/.config/ecran-cnc/parametres.json` : adresse de gSender, dossiers des G-code, caméra, contact, écran de démarrage,
et sous `machine` l'épaisseur de la cale, les vitesses et la marge des limites.
La liste complète, avec les valeurs par défaut : [docs/REGLAGES.md](docs/REGLAGES.md).

## Publier une version

Changer `version` dans `[workspace.package]` de `Cargo.toml` (un seul endroit pour les deux paquets), lancer `cargo build`
pour mettre `Cargo.lock` à jour, noter la version dans `CHANGELOG.md`, pousser, puis créer la version `v2.3.1` dans « Releases » sur GitHub, ou envoyer l'étiquette `v2.3.1`.
GitHub compile pour le Pi et publie. L'écran cherche toutes les 6 heures ; il installe pendant la veille,
jamais pendant un usinage ou une préparation. Il vérifie l'empreinte SHA-256 donnée par GitHub, lance la nouvelle version,
et revient tout seul à la précédente si elle ne s'affiche pas. Seules ces deux versions restent sur la carte.

## Développer

Deux paquets, séparés comme dans une application Tauri : le **cœur** sait et commande, l'**interface** dessine et demande.
L'interface lit une copie de l'état (`Coeur::etat`), demande par `Coeur::executer(Commande)` et se fait réveiller (`Reveil`).

| Dossier | Rôle |
| --- | --- |
| `coeur/` | le cœur : état, liaison avec gSender, règles de sécurité, G-code, mises à jour. Aucune bibliothèque graphique |
| `coeur/src/jumeau/` | le jumeau numérique : fausse carte GRBL, monde physique, faux gSender |
| `coeur/tests/commandes.rs` | essais des règles de sécurité, sans écran ni machine |
| `src/ui/` | l'interface ; `src/ui/vues/` a un fichier par écran |
| `src/trois_d/` | formes, scènes et rendu 3D |
| `outils/parcours.py` | une séance complète sur l'écran en démonstration, bouton par bouton |
| `outils/cuire_modele.py` | fabrique `src/trois_d/cnc.bin`, le modèle 3D de la machine, depuis l’export de la CAO |
| `installation/` | installation sur le Pi, lancement et retour à la version précédente |

À lire : [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), [docs/SECURITE.md](docs/SECURITE.md), [docs/JUMEAU.md](docs/JUMEAU.md), [CHANGELOG.md](CHANGELOG.md).

Avant de pousser, ce que GitHub vérifie à chaque pull request :

```
cargo fmt --all --check
cargo clippy --workspace --all-targets --features essai -- -D warnings
cargo test --workspace
cargo build --features essai && python3 outils/parcours.py target/debug/ecran-cnc
```

La dernière ligne demande un écran (ou `xvfb-run`). L'option `essai` ajoute le pilotage par l'entrée standard
(`liste`, `tap <bouton>`, `tenir <bouton> <ms>`) ; elle n'est pas dans le programme publié.

Le dossier `site/` contient le site public ; voir [CONTRIBUTING.md](CONTRIBUTING.md#modifier-ce-site).

## Contribuer

Raconter un essai sur votre machine aide déjà : [ouvrir un sujet](https://github.com/Arthuros120/ecran-cnc/issues/new/choose).
Pour un changement, lire [CONTRIBUTING.md](CONTRIBUTING.md). Arthur valide et fusionne seul, pour l'instant.

## Licence

[GPL-3.0 ou ultérieure](LICENSE), © 2026 Arthur Hamelin et les contributeurs. Police Barlow : licence OFL, voir `polices/OFL.txt`.

gSender est un logiciel de Sienci Labs, publié séparément sous GPL-3.0. Ce projet en est indépendant : Sienci Labs ne l'a ni fait, ni vérifié.
