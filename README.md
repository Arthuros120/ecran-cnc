# Écran de la CNC

Un écran tactile de 800 x 480 posé à côté de [gSender](https://github.com/Sienci-Labs/gsender), pour une petite CNC GRBL.
Écrit en Rust avec [egui](https://github.com/emilk/egui), pour un Raspberry Pi 4.

gSender garde toujours la main. Cet écran se branche à côté, comme un client de plus : il n'ouvre et ne ferme jamais
la connexion de la CNC, ne charge aucun fichier et ne change aucun réglage.

- **Préparation guidée** : Home, pièce, zéro X et Y, fraise, test du contact, palpage du Z, retrait de la cale.
  Démarrer reste bloqué tant que tout n'est pas fait, ou si le fichier descend plus bas que la machine.
- **Usinage** : avancement, trajet en 3D, pause et arrêt sans perte de position.
- **Fonctions rapides** : déplacer, fraise en haut, aller au zéro de la pièce.
- **Téléphone et tablette** : un QR code ouvre gSender.
- **Configurations** : versions numérotées des réglages, au format « Import » de gSender.
- **Quitter vers le bureau** (dans Paramètres) : rend le petit écran au Raspberry Pi ; un bouton « Ouvrir l'écran CNC » y reste pour revenir.
- **Veille**, **paramètres** et **mises à jour automatiques**.

Les boutons qui font bouger la machine se maintiennent 0,8 s. L'arrêt d'urgence de la machine reste la seule vraie sécurité.

## Essayer sans machine

```
cargo run --release -- --demo
```

## Installer sur le Pi

Télécharger `ecran-cnc-linux-aarch64` et `installation.tar.gz` depuis « Releases », puis, CNC au repos :

```
tar xzf installation.tar.gz
sh installation/installer.sh ecran-cnc-linux-aarch64 DSI-1
```

`desinstaller.sh` remet l'écran précédent. Réglages facultatifs dans `~/.config/ecran-cnc/parametres.json` :
`gsender` (« hôte:port », trouvé tout seul sinon), `camera` (adresse de sa page) et `contact` (qui appeler).

## Publier une version

Changer `version` dans `Cargo.toml` (et `Cargo.lock`), pousser, puis créer la version `v2.0.1` dans « Releases » sur GitHub, ou envoyer l'étiquette `v2.0.1`.
GitHub compile pour le Pi et publie. L'écran cherche toutes les 6 heures ; il installe pendant la veille,
jamais pendant un usinage ou une préparation. Il vérifie l'empreinte SHA-256 donnée par GitHub, lance la nouvelle version,
et revient tout seul à la précédente si elle ne s'affiche pas.

## Développer

| Dossier | Rôle |
| --- | --- |
| `src/etat.rs` | ce que l'écran sait de la machine, sans réseau, testé |
| `src/gsender.rs` | liaison socket.io et commandes |
| `src/ui/` | les écrans |
| `src/trois_d/` | formes, scènes et rendu 3D |
| `outils/cuire_modele.py` | fabrique `src/trois_d/cnc.bin`, le modèle 3D de la machine, depuis l’export de la CAO |
| `src/maj.rs`, `installation/lancer.sh` | mises à jour et retour en arrière |

Police Barlow : licence OFL, voir `polices/OFL.txt`.
