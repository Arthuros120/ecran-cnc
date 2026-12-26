# Installation

L'écran est un prototype. Il a été fait pour une petite CNC de type 3018 et marche sur une seule machine à ce jour.
Lisez « Ce qu'il faut » avant de l'essayer sur la vôtre.

## Ce qu'il faut

- Un **Raspberry Pi 4** (ou plus récent) avec **Raspberry Pi OS 64 bits** et son bureau d'origine (labwc).
- Un **petit écran tactile de 800 x 480**, en plus de l'écran principal ou du bureau à distance où tourne gSender.
- **gSender** installé et lancé sur ce Pi, connecté à la CNC en USB. L'écran a été fait avec gSender 1.6.6.
- Une CNC pilotée par **GRBL 1.1**, avec :
  - des **capteurs de fin de course** et le Home activé (`$22=1`) : toute la préparation commence par un Home ;
  - les **courses** réglées dans la carte (`$130`, `$131`, `$132`) : l'écran s'en sert pour refuser ce qui sortirait de la machine ;
  - un **palpeur** branché sur l'entrée « probe » : une pince sur la fraise et une cale conductrice.

Sans capteurs de fin de course ou sans palpeur, la préparation guidée ne peut pas se finir.

## Installer

Dans un terminal du bureau du Pi, CNC au repos :

```
curl -fsSL https://github.com/Arthuros120/ecran-cnc/releases/latest/download/installation.tar.gz | tar xz
sh installation/installer.sh
```

Le script télécharge la dernière version, cherche le petit écran, range le programme dans `~/ecran-cnc-v2`
et le fait démarrer avec le bureau. Il ne redémarre ni gSender ni le Pi. Il affiche la commande pour lancer l'écran tout de suite.

S'il ne trouve pas le petit écran (aucun, ou plusieurs, en 800 x 480), donnez son nom, lu dans la commande `wlr-randr` :

```
sh installation/installer.sh "" DSI-1
```

Pour installer un programme déjà téléchargé : `sh installation/installer.sh ecran-cnc-linux-aarch64 DSI-1`.

## Ce que l'installation change

| Quoi | Où |
| --- | --- |
| Le programme, deux versions au plus | `~/ecran-cnc-v2/` |
| Le démarrage avec le bureau | `~/.config/autostart/ecran-cnc.desktop` |
| Le logo et sa fiche, pour la barre des tâches | `~/.local/share/icons/hicolor/scalable/apps/ecran-cnc.svg` et `~/.local/share/applications/ecran-cnc.desktop`, posés par l'écran à son lancement |
| La règle qui pose la fenêtre sur le petit écran | un bloc `ecran-cnc-v2` dans `~/.config/labwc/rc.xml` (l'original est gardé en `rc.xml.avant-ecran-cnc-v2`) |

Ensuite l'écran écrit ses réglages et son journal dans `~/.config/ecran-cnc/`, et les versions de configuration dans `~/configurations-cnc/`.

## Mises à jour

L'écran cherche une nouvelle version toutes les 6 heures et l'installe pendant une veille, machine au repos.
Si la nouvelle version ne s'affiche pas, la précédente revient toute seule.
« À la main » dans Paramètres arrête les installations automatiques.

## Désinstaller

```
sh ~/ecran-cnc-v2/desinstaller.sh
```

Il arrête l'écran, retire le démarrage automatique et la règle du bureau. Il n'efface aucun fichier.

## Essayer sans machine

Sur un PC ou un Mac, avec Rust : `cargo run --release -- --demo`, ou `--jumeau` pour la fausse CNC complète
(voir [JUMEAU.md](JUMEAU.md)).
