# Installer l’écran

Deux commandes installent l’écran à côté de gSender. Elles ne redémarrent ni gSender ni le Raspberry Pi.

!!! attention "Installation encore jeune"
    L’installation automatique est arrivée avec la version 2.6.0. Elle a été essayée en simulation, pas encore sur un Raspberry Pi neuf. Si elle bloque chez vous, [dites-le](https://github.com/Arthuros120/ecran-cnc/issues/new/choose).

Avant de commencer, le [Raspberry Pi](raspberry-pi.html) doit être prêt et [gSender](gsender.html) doit faire marcher la machine seul.

## 1. Installer

CNC au repos, dans un terminal du bureau du Pi :

```
curl -fsSL https://github.com/Arthuros120/ecran-cnc/releases/latest/download/installation.tar.gz | tar xz
sh installation/installer.sh
```

Le script télécharge la dernière version, cherche le petit écran et fait démarrer le programme avec le bureau. Il affiche à la fin la commande pour lancer l’écran tout de suite.

S’il ne trouve pas le petit écran, donnez-lui son nom, lu avec `wlr-randr` :

```
sh installation/installer.sh "" DSI-1
```

## 2. Premier lancement

L’accueil doit montrer la position de la machine. S’il affiche « Connexion », touchez votre CNC dans la liste.

Faites ce premier essai **sans fraise ni pièce, la main sur l’arrêt d’urgence** : un Home, puis un petit déplacement dans chaque sens. Si un axe part du mauvais côté, arrêtez-vous là et [racontez-le](https://github.com/Arthuros120/ecran-cnc/issues/new/choose). L’écran suppose le Home en haut du Z et des positions machine négatives, comme GRBL le fait d’origine.

## 3. Adapter à votre machine {#reglages}

Tout est facultatif, sauf l’épaisseur de la cale si la vôtre ne fait pas 1,6 mm. Les réglages sont dans `~/.config/ecran-cnc/parametres.json`, un fichier texte à créer s’il n’existe pas :

```json
{
  "enseigne": ["MON ATELIER", "CNC"],
  "contact": "le voisin",
  "machine": { "cale": 15, "vitesse_xy": 600, "vitesse_trajet": 800 }
}
```

Les quatre premières lignes de ce tableau se rangent sous `machine`, comme dans l’exemple.

| Clé | Par défaut | Rôle |
| --- | --- | --- |
| `cale` | 1,6 mm | Épaisseur de votre cale de palpage. |
| `descente_palpage` | 15 mm | Descente maximale pendant le palpage. |
| `vitesse_xy`, `vitesse_z` | 1000 et 100 mm/min | Déplacements à la main. |
| `vitesse_trajet` | 1500 mm/min | Tour du contour et retour au zéro. |
| `gsender` | trouvé tout seul | Adresse de gSender, si l’écran ne le trouve pas. |
| `dossiers` | votre dossier personnel | Où chercher les fichiers G-code. |
| `contact` | aucun | Qui appeler, affiché sur l’écran d’alarme. |
| `enseigne` | Hamelin Engineering | Les deux lignes de l’écran de démarrage. `""` le supprime. |

Le fichier est relu au lancement de l’écran. La [liste complète des réglages](https://github.com/Arthuros120/ecran-cnc/blob/main/docs/REGLAGES.md) donne les bornes de chaque valeur.

Ne se règlent pas : la taille de 800 × 480, le français, et la machine en 3D, qui est toujours la 3018 d’origine.

## Mises à jour

L’écran cherche une nouvelle version toutes les 6 heures et l’installe pendant une veille, machine au repos. Si elle ne s’affiche pas, la précédente revient toute seule. Pour décider vous-même, choisissez « À la main » dans Paramètres.

## Désinstaller

```
sh ~/ecran-cnc-v2/desinstaller.sh
```

L’écran s’arrête et ne démarre plus avec le bureau. Vos réglages et le programme restent sur la carte. Ce que l’installation change, fichier par fichier, est [dans la documentation](https://github.com/Arthuros120/ecran-cnc/blob/main/docs/INSTALLATION.md).
