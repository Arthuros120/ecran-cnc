# Journal des versions

## À venir

- **Jumeau numérique** (`ecran-cnc --jumeau`) : une fausse CNC complète pour essayer l'écran sans la machine,
  avec une fenêtre 3D où la pièce se creuse. Voir [docs/JUMEAU.md](docs/JUMEAU.md).

## 2.6.0

Pour une autre machine que celle d'origine. Sans réglage, rien ne change.

- **Réglages de la machine** dans `parametres.json`, sous `machine` : épaisseur de la cale, descente et vitesses du palpage,
  vitesses des déplacements et des trajets, marge des limites. Chaque valeur a des bornes ; hors bornes, la valeur
  par défaut est gardée. Voir [docs/REGLAGES.md](docs/REGLAGES.md).
- `enseigne` : les deux lignes de l'écran de démarrage, ou rien. `depot` : dépôt des mises à jour d'une version dérivée.
- **Le logo comme icône** de la fenêtre, dans la barre des tâches et dans le Dock. Sur un écran installé, il se pose
  tout seul au prochain lancement. La fenêtre de la fausse CNC du jumeau a le même logo sur fond sombre, et les deux
  fenêtres du jumeau commencent par « Jumeau · ».
- **Installation en deux lignes** sur un Raspberry neuf : `installer.sh` télécharge la dernière version et trouve
  le petit écran tout seul. Voir [docs/INSTALLATION.md](docs/INSTALLATION.md).

## 2.5.0

- **Après un arrêt, la préparation n'est plus toute à refaire.** Un usinage arrêté machine au repos garde le Home,
  la pièce et le zéro X et Y : l'écran reprend à l'étape de la fraise. Si la carte est passée en alarme
  (arrêt en plein mouvement, arrêt d'urgence), tout reste à refaire depuis le Home, comme avant.
- **Le palpage n'est plus redemandé à chaque fois.** Après un arrêt, une pièce terminée ou un changement de fichier,
  l'écran demande « Même fraise ? » : « Garder » reprend le palpage d'avant, « Refaire » le recommence.
  Un nouveau Home ou une alarme effacent le palpage gardé.
- **Bouton « Fichier » pendant la préparation** : charger un fichier ou en changer sans quitter la préparation.
  La profondeur et la largeur du nouveau fichier sont contrôlées avant Démarrer.

## 2.4.1

- **Corrigé, arrêt d'urgence pendant un usinage** : si la carte redémarre en plein usinage, l'écran restait sur
  « Usinage en cours ». Il montre maintenant l'alarme. « Refaire le Home » arrête d'abord l'envoi du fichier dans gSender,
  qui sinon pouvait le reprendre au milieu après le Home. Le défaut existait depuis la 2.0.
- **Corrigé** : dans le journal, la durée d'un usinage terminé était comptée mille fois trop grande.
- **Démarrer est refusé si le fichier est plus large que la course** X ou Y, compté depuis le zéro de la pièce
  (« Fichier trop large »), comme il l'était déjà pour un fichier trop profond.

## 2.4.0

- **Journal de bord** (Paramètres > Journal de bord) : l'écran note, avec la date et l'heure, les connexions et coupures
  de la CNC et de gSender, les alarmes, le Home, les usinages (démarrés, en pause, terminés, arrêtés) et les messages
  affichés. Les 400 dernières lignes sont gardées dans `~/.config/ecran-cnc/journal.txt`.
  « Lire sur téléphone » affiche un QR code : le journal s'ouvre en texte, à copier ou à envoyer.
  Cette page ne commande rien et se ferme quand on quitte l'écran du journal.

Le reste du travail est à l'intérieur ; les autres écrans et les gestes ne changent pas.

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
