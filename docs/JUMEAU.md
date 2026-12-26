# Jumeau numérique

Une fausse CNC complète, dans le programme lui-même, pour essayer l'écran sans la machine ni le Raspberry Pi :
sur un ordinateur de bureau, on fait le Home, le zéro, le palpage et un usinage, et on regarde la machine bouger
et la pièce se creuser en 3D.

```
cargo run --release -- --jumeau
```

Deux fenêtres s'ouvrent :

- **l'écran de la CNC**, exactement celui du Pi (800 × 480) ;
- **la fausse CNC** : la machine en 3D, et tout ce qu'on lui ferait avec les mains, debout devant elle.

## Il ne peut pas commander la vraie CNC

- En mode jumeau, le cœur n'ouvre **aucune connexion réseau** vers gSender : `Coeur::simule` remplace la liaison
  par une prise interne au programme. Le jumeau n'ouvre **aucun port série** non plus ; `/dev/ttyUSB0` n'est chez lui
  qu'un nom affiché dans la liste des ports.
- Ses données vivent dans **son propre dossier**, `~/jumeau-cnc` (ou celui que donne `JUMEAU_CNC`) : paramètres de
  l'écran, configurations enregistrées, réglages provisoires d'une mesure de course, mémoire de la fausse carte.
  Rien de ce qu'on y fait ne peut être rejoué plus tard sur la vraie machine, même si le jumeau est lancé sur le Pi.
- Pas de mise à jour automatique en mode jumeau.

Les deux fenêtres le rappellent : leur titre commence par « Jumeau · », et celle de la fausse CNC a le logo sur fond sombre.

## Comment il est fait

```text
 écran ──trames──▶ passerelle.rs ──octets──▶ grbl.rs ──moteurs──▶ monde.rs
       ◀─événements─ (faux gSender) ◀─lignes── (fausse carte) ◀─capteurs── (machine, pièce)
```

Tout est dans `coeur/src/jumeau/`, sans aucune bibliothèque graphique. Le pas de temps est de 1 ms.

| Fichier | Rôle |
| --- | --- |
| `grbl.rs` | une carte GRBL 1.1f : elle reçoit les mêmes octets qu'une vraie carte et répond les mêmes lignes |
| `monde.rs` | la vérité physique : où sont vraiment les axes, les capteurs, la pièce, la cale, la pince, la fraise |
| `passerelle.rs` | un faux gSender 1.6.6 : il parle à l'écran comme le vrai, et à la carte par un faux câble USB |
| `mod.rs` | `Jumeau` assemble les trois ; `tourner` le fait vivre face à la `Prise` du cœur |
| `essais.rs` | le jumeau entier face à l'état de l'écran, sans fenêtre, en temps simulé |
| `exemples/` | les G-code copiés dans `~/jumeau-cnc/gcode` au premier lancement |

La fenêtre (`src/ui/jumeau.rs`) ne fait que lire et changer le `Monde`. Elle ne passe jamais de commande à la place
de l'écran. La vue 3D est celle de l'écran (`src/trois_d/`), avec une scène de plus : la pièce est une grille de
hauteurs de 0,5 mm de côté, redessinée quand la fraise enlève de la matière.

La carte **ne sait pas** où sont les axes : comme la vraie, elle compte ses pas. Si un axe tape en butée ou si la
carte est coupée en plein mouvement, sa position et la vraie se séparent, et seul un Home les réunit. La fenêtre
montre les deux.

## Ce qui est simulé

**La carte** (d'après le code source de GRBL 1.1f) : tampon de réception de 128 octets, file de 15 mouvements avec
anticipation des virages (`$11`), vitesses et accélérations par axe (`$110` à `$122`), pause et reprise (`!`, `~`),
déplacements `$J=` et leur annulation, remise à zéro (alarme 3 en plein mouvement), limites logicielles (alarme 2,
`error:15` pour un `$J=`), capteurs de fin de course (alarme 1), cycle de Home complet en deux passes (alarmes 6, 8
et 9), palpage `G38.2` à `G38.5` (alarmes 4 et 5, ligne `[PRB:…]`), `G0` à `G3`, `G4`, `G10 L2/L20`, `G28`, `G30`,
`G53` à `G59`, `G90`, `G91`, `G92`, `M0` à `M9`, `M30`, et `$$`, `$#`, `$G`, `$I`, `$X`, `$H`, `$SLP`, `$RST=`,
`$n=valeur`. Le compte rendu d'état suit `$10`.

**Le monde** : butées mécaniques un peu au-delà des capteurs, capteurs aux deux bouts de chaque axe (décochable),
broche qui met du temps à démarrer et à s'arrêter, pièce de bois de 120 × 80 mm (6, 12 ou 18 mm d'épaisseur), cale
de 1,6 mm, pince, interrupteur, arrêt d'urgence, câble USB.

**Le faux gSender** (d'après le code source de gSender 1.6.6) : interrogation de la carte toutes les 250 ms, envoi
du fichier ligne à ligne sans dépasser le tampon, pause, reprise et arrêt dans le même ordre et avec les mêmes délais
que le vrai, pause du fichier sur `M0`, `M1` et `M6`, arrêt sur une erreur de la carte, fin de fichier.

Les réglages de la fausse carte sont ceux relevés sur la vraie machine le 25/12/2026 (courses 295 × 166 × 73 mm).

## Ce que la fenêtre signale

Le journal « Ce qui arrive à la machine » note ce qu'on ne verrait qu'en vrai :

- un axe qui tape en butée (pas perdus) ;
- la fraise qui écrase la cale ou descend dans le plateau ;
- la fraise qui entre dans la matière broche arrêtée, ou en déplacement rapide ;
- une passe très profonde ;
- un arrêt net en plein mouvement (coupure, remise à zéro) : position perdue.

« Ce qui passe sur le câble USB » montre chaque ligne envoyée à la carte et chaque réponse.

## Scénarios à essayer

| Scénario | Comment |
| --- | --- |
| Séance normale | Home, zéro sur le coin du bois, essai du contact, palpage, `plaque-exemple.nc` |
| Pince oubliée | palper avec la cale posée mais sans la pince : la fraise force sur la cale, alarme 5 |
| Pause dans le fichier | `pause-en-route.nc` s'arrête sur un `M0` |
| Fichier trop profond | `trop-profond.nc` : l'écran le refuse avant de démarrer (« Fichier trop profond ») |
| Fichier trop large | `trop-large.nc` : l'écran le laisse partir ; la carte s'arrête sur l'alarme 2 avant de sortir de sa course |
| Ligne refusée par la carte | `ligne-fausse.nc` contient un `G7` : `error:20`, gSender met le fichier en pause |
| Arrêt d'urgence | l'enfoncer en plein usinage, puis le relâcher : alarme, Home à refaire |
| Câble arraché | décocher « Câble USB branché » en plein mouvement |
| Capteur enfoncé | maintenir « Appuyer X » pendant un déplacement : alarme 1 |
| Capteur coincé loin du Home | couper le courant, pousser un axe jusqu'au bout, rallumer, lancer le Home |
| Mesure de course | Paramètres > Limites, avec le capteur ou à l'œil |

Le temps peut aller 2, 5 ou 10 fois plus vite. L'écran, lui, compte ses délais en temps réel : figer le temps lui
fait croire, à raison, que la CNC ne répond plus.

## À vérifier sur la vraie machine

Le jumeau suit le code de GRBL et de gSender, et les mesures prises sur la machine. Quatre points n'ont pas pu être
vérifiés et sont des hypothèses :

1. **Ouvrir le port redémarre la carte** (signal DTR du CH340) : alarme « Home à faire » et position oubliée.
2. **L'arrêt d'urgence coupe la même alimentation que l'interrupteur** : la carte se tait, elle ne passe pas en alarme
   tant qu'il est enfoncé.
3. **Il y a un capteur au bout opposé au Home** sur chaque axe (case à décocher dans la fenêtre si ce n'est pas le cas).
4. **La hauteur de la fraise** : son bout est à 72 mm du plateau quand le Z est en haut.

Ne sont pas simulés : le mode vérification (`$C`), la porte de sécurité, les lignes de démarrage (`$N`), le mode
laser, les arcs hors du plan XY, les efforts de coupe (une passe trop profonde est signalée, elle ne fait pas caler
la broche), et les arrêts pour changement d'outil au-delà de la pause du fichier.

## Essais automatiques

```
cargo test -p ecran-cnc-coeur jumeau
```

Vingt-deux essais : la carte seule (Home, limites, pause, `$J=`, arcs, palpage, tampon de réception), le monde seul
(capteurs, butées, palpeur, usinage, casse), et le jumeau entier face à l'état de l'écran (allumage et Home, palpage
avec la cale, usinage complet de `plaque-exemple.nc`, pause, arrêt et reprise, arrêt net et pas perdus, refus de la
carte, câble et courant, mémoire de la carte).
