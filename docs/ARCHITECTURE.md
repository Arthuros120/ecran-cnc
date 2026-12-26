# Architecture

L'application est faite de deux paquets Rust, séparés comme dans une application Tauri :
un **cœur** qui sait et commande, une **interface** qui dessine et demande.

```
 doigt ──► interface (src/)  ──Commande──►  cœur (coeur/)  ──socket.io──►  gSender ──USB──► carte GRBL
              ▲      │                        │    ▲
              │      └──── Coeur::etat() ◄────┘    └── événements de gSender
              └────────────── Reveil ◄── « l'état a changé »
```

## Les trois règles

1. **L'interface lit** une copie de l'état : `Coeur::etat()` rend un `Etat` cloné. Le modifier ne change rien dans le cœur.
2. **L'interface demande** par `Coeur::executer(Commande)`. C'est le seul chemin vers la machine. L'appel ne bloque jamais :
   une action longue (Home, palpage, contour, arrêt) tourne dans son propre fil, et son avancement se lit dans l'état.
3. **Le cœur réveille** l'interface par `Reveil` quand l'état a changé. Le cœur ne connaît ni egui ni aucune bibliothèque graphique.

Conséquence : une règle de sécurité ne peut pas être contournée par un écran mal écrit. Chaque commande est vérifiée
dans le cœur, à l'arrivée, avec l'état du moment (voir [SECURITE.md](SECURITE.md)). L'interface grise aussi ses boutons,
mais seulement pour le confort.

## Le cœur (`coeur/`, paquet `ecran-cnc-coeur`)

| Fichier | Rôle |
| --- | --- |
| `lib.rs` | `Coeur`, la poignée que l'interface garde ; distribue chaque `Commande` |
| `commande.rs` | `Commande` : la liste de tout ce que l'interface peut demander |
| `etat.rs` | `Etat` : ce que l'écran sait de la machine. Aucun réseau, tout se teste. États typés `Machine` et `Flux` |
| `gsender.rs` | liaison socket.io avec gSender, actions longues, `Prise` pour brancher une machine simulée |
| `demo.rs` | la CNC de démonstration (`--demo`), écrite sur `Prise` |
| `jumeau/` | le jumeau numérique (`--jumeau`) : fausse carte GRBL, monde physique, faux gSender. Voir [JUMEAU.md](JUMEAU.md) |
| `gcode.rs` | lecture d'un G-code : tracé, dimensions, profondeur, contour |
| `fichiers.rs` | recherche des G-code sur le Pi, aperçu lu à part |
| `calibrage.rs` | mesure des limites `$130`, `$131`, `$132` |
| `configs.rs` | versions numérotées des réglages |
| `reglages.rs` | `parametres.json` |
| `journal.rs` | journal de bord : un fil compare l'état cinq fois par seconde et note ce qui a changé ; page en lecture seule pour un téléphone (port 8101), ouverte seulement pendant que son QR code est affiché |
| `maj.rs` | mises à jour depuis GitHub |
| `reveil.rs` | `Reveil` |
| `tests/commandes.rs` | essais des règles de sécurité, par les commandes, sans écran ni machine |

### Les fils et le verrou

- Le fil **d'écoute** lit la socket de gSender et applique chaque événement à l'état (`Etat::evenement_lu`).
- Chaque **action longue** a son fil, lancé par `Liaison::a_part`.
- L'**interface** tourne dans le fil principal.

Tous partagent un seul `Mutex<Etat>`. Règle : on ne garde jamais ce verrou pendant un travail long.
La lecture d'un G-code (plusieurs dizaines de millisecondes pour un gros fichier) se fait **avant** de prendre le verrou
(`Lecture::faire`), pour que l'écran et le bouton Stop n'attendent jamais.

### Ce qui passe par gSender

Le cœur est un client socket.io de gSender (port 8000), comme l'est la fenêtre de gSender elle-même.
Il écoute surtout `controller:state`, `controller:settings`, `sender:status`, `file:load`, `file:unload`,
`serialport:open` et `serialport:close`, et envoie des `command` (`gcode`, `gcode:start`, `gcode:pause`,
`gcode:resume`, `gcode:stop`, `homing`, `jog:cancel`, `reset`…). Il ne ferme jamais la connexion de la CNC.

### Brancher une machine simulée

`Coeur::simule(reveil, |prise: Prise| …)` remplace gSender et la machine par une fonction qui tourne dans son fil :

- `prise.recevoir()` rend ce que l'écran envoie (les mêmes trames que pour gSender) ;
- `prise.emettre(nom, &[valeurs])` répond par un événement, comme gSender le ferait ;
- un fichier chargé sur l'écran arrive par la trame `ecran:fichier`.

La démonstration et les essais de `tests/commandes.rs` passent par là. Le jumeau numérique (`jumeau::tourner`) s'y branche de la même façon.

## L'interface (`src/`, paquet `ecran-cnc`)

| Dossier | Rôle |
| --- | --- |
| `main.rs` | arguments, fenêtre, lancement |
| `ui/mod.rs` | `App` : garde le `Coeur`, choisit l'écran, `faire(Commande)` |
| `ui/vues/` | un fichier par écran : accueil, préparation, déplacement, usinage, connexion, fichiers, configurations, téléphone, paramètres, veille |
| `ui/limites.rs` | l'écran de mesure des limites |
| `ui/base.rs`, `ui/bouton.rs` | couleurs, polices, boutons, appui maintenu |
| `ui/enseigne.rs` | l'écran de démarrage |
| `ui/essai.rs` | pilotage par l'entrée standard, pour les essais (option de compilation `essai`) |
| `trois_d/` | formes, scènes et rendu 3D ; `cnc.bin` est fabriqué par `outils/cuire_modele.py` |

## Mises à jour

`maj.rs` interroge GitHub toutes les 6 heures. Une version plus récente est téléchargée, son empreinte SHA-256 vérifiée,
puis installée seulement pendant la veille, machine au repos. Le programme sort alors avec le code 42 ;
`installation/lancer.sh` lance la nouvelle version et revient à la précédente si elle ne s'affiche pas.
