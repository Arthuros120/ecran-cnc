# Essayer sans machine

Le programme contient une fausse CNC complète. Elle sert à découvrir l’écran, à s’entraîner et à vérifier un changement avant de toucher une vraie machine.

<video controls preload="none" poster="images/jumeau.webp" src="images/jumeau.mp4" width="1600" height="588" aria-label="Le jumeau numérique usine une pièce. Vidéo sans son."></video>

## Lancer la fausse CNC

Il faut un ordinateur sous macOS ou Linux et [Rust](https://rustup.rs) 1.95 ou plus récent. Windows n’a pas été essayé.

```
git clone https://github.com/Arthuros120/ecran-cnc
cd ecran-cnc
cargo run --release -- --jumeau
```

La première compilation prend quelques minutes. Deux fenêtres s’ouvrent : l’écran, identique à celui du Raspberry Pi, et la fausse machine en 3D avec tout ce qu’on lui ferait à la main.

!!! attention "Elle ne peut pas commander une vraie CNC"
    En mode jumeau, le programme ne se connecte pas à gSender et n’ouvre aucun port série. Ses données restent dans `~/jumeau-cnc`.

## Quoi essayer

| Situation | Comment |
| --- | --- |
| Une séance normale | Home, zéro au coin du bois, contact, palpage, puis `plaque-exemple.nc`. |
| La pince oubliée | Posez la cale sans mettre la pince, puis palpez : la fraise force sur la cale. |
| Un fichier trop profond | Chargez `trop-profond.nc` : l’écran refuse de démarrer. |
| L’arrêt d’urgence | Enfoncez-le en plein usinage, puis suivez l’écran rouge. |
| Le câble arraché | Décochez « Câble USB branché » pendant un mouvement. |

Le temps peut aller jusqu’à dix fois plus vite. [La documentation du jumeau](https://github.com/Arthuros120/ecran-cnc/blob/main/docs/JUMEAU.md) dit ce qui est simulé et ce qui reste une hypothèse.

## Une version plus simple

```
cargo run --release -- --demo
```

L’écran seul, avec une machine qui répond toujours bien.
