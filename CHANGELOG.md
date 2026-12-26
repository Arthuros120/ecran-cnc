# Journal des versions

## À venir

Rien ne change dans les écrans ni dans les gestes. Le travail est à l'intérieur.

- **Cœur et interface séparés**, comme dans Tauri : l'interface lit l'état, demande par des commandes, et se fait réveiller.
  Le cœur se compile et s'essaie sans écran. Voir [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).
- **Règles de sécurité vérifiées dans le cœur**, à l'arrivée de chaque commande, et couvertes par dix essais
  automatiques. Voir [docs/SECURITE.md](docs/SECURITE.md). Quatre refus ajoutés : Home pendant un usinage,
  pause hors usinage, reprise hors pause, palpage validé à la main.
- **Corrigé** : dans « Choisir un fichier », l'aperçu pouvait garder le tracé du fichier touché juste avant.
- **Corrigé** : un `parametres.json` illisible n'est plus remplacé par un fichier vide, il est mis de côté
  (`parametres.json.illisible`). Une clé écrite à la main et inconnue de l'écran n'est plus effacée.
- **Corrigé** : un arc faux dans le programme de démonstration.
- Un gros G-code est lu sans bloquer l'écran ni le bouton Stop, et n'est plus relu s'il est déjà connu.
- Une machine simulée se branche à la place de gSender (`Coeur::simule`), avec les mêmes surveillances que la vraie.
- Contrôles à chaque pull request : format, avertissements, essais, et une séance complète sur l'écran
  en démonstration (`outils/parcours.py`).
- États de la carte typés, un fichier par écran, format rustfmt.

## 2.3.1

- L'écran de démarrage « Hamelin Engineering » fait partie de l'application.

## 2.3.0

- Voir le contour : le tour se fait sans arrêt en chemin.
- Écran de démarrage.

## 2.2.0

- Paramètres > Limites : mesurer la course X, Y et Z avec le capteur ou à la main, et écrire `$130`, `$131`, `$132`.

## 2.1.0

- Voir le contour avant de démarrer : tour de la zone à usiner, fraise en haut, avec Stop.

## 2.0.3

- Connecter la CNC depuis l'écran quand gSender n'en a aucune.
- Aller au zéro X et Y, avec Stop en route.
- Seules deux versions restent sur la carte.

## 2.0.2

- Choisir un fichier G-code du Pi.
- Roue de déplacement à 8 directions.

## 2.0.1

- Quitter vers le bureau du Pi, et bouton pour rouvrir l'écran.
- La vraie machine en 3D.
- Appuis très brefs pris en compte ; un Home lancé depuis une alarme n'est plus oublié.

## 2.0.0

- Écran tactile de la CNC en Rust, avec mises à jour automatiques.
