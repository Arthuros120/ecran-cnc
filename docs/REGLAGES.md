# Réglages

Tout est facultatif. Sans aucun réglage, l'écran se comporte comme sur la machine pour laquelle il a été fait.

## Ce que l'écran lit dans la carte

Rien à écrire : ces valeurs viennent des réglages GRBL, par gSender.

| Réglage GRBL | Sert à |
| --- | --- |
| `$130`, `$131` | refuser un contour ou un fichier plus large que la course X et Y |
| `$132` | refuser un fichier trop profond, limiter la descente du palpage |

Paramètres > Limites mesure les courses et écrit `$130`, `$131`, `$132`, après accord.

## Sur l'écran

Paramètres : délai de veille, écran de veille (machine 3D ou horloge), dessins animés ou fixes,
mises à jour automatiques ou à la main.

## Dans `~/.config/ecran-cnc/parametres.json`

Un fichier JSON, à écrire à la main, écran arrêté ou non ; il est relu au lancement de l'écran.
L'écran ne retire jamais une clé qu'il ne connaît pas, et met de côté un fichier illisible au lieu de l'écraser.

| Clé | Par défaut | Rôle |
| --- | --- | --- |
| `gsender` | trouvé tout seul | « hôte:port » de gSender, par exemple `"192.168.1.20:8000"` |
| `dossiers` | le dossier personnel | liste des dossiers où chercher les fichiers G-code |
| `camera` | aucune | adresse de la page d'une caméra, proposée en QR code |
| `contact` | aucun | qui appeler en cas de doute, affiché sur l'écran d'alarme |
| `enseigne` | `["HAMELIN", "Engineering"]` | les deux lignes de l'écran de démarrage ; `""` le supprime |
| `depot` | `Arthuros120/ecran-cnc` | dépôt GitHub des mises à jour, pour une version dérivée |
| `machine` | voir ci-dessous | ce qui dépend de la machine |

### `machine`

Une valeur absente, mal écrite ou hors des bornes est ignorée : la valeur par défaut est gardée.

| Clé | Par défaut | Bornes | Rôle |
| --- | --- | --- | --- |
| `cale` | 1,6 | 0,1 à 50 | épaisseur de la cale de palpage, en mm |
| `descente_palpage` | 15 | 3 à 50 | descente maximale du palpage, en mm |
| `vitesse_palpage` | 100 | 10 à 300 | première descente du palpage, en mm/min |
| `vitesse_palpage_lente` | 40 | 5 à 100 | seconde descente, qui donne la mesure, en mm/min |
| `vitesse_xy` | 1000 | 50 à 5000 | déplacements à la main en X et Y, en mm/min |
| `vitesse_z` | 100 | 20 à 2000 | déplacements à la main en Z, en mm/min |
| `vitesse_trajet` | 1500 | 50 à 5000 | contour et retour au zéro, en mm/min |
| `marge_limites` | 2 | 0,5 à 20 | marge entre la butée mesurée et la limite proposée, en mm |

Exemple, pour une cale de 15 mm et une machine plus lente :

```json
{
  "enseigne": ["MON ATELIER", "CNC"],
  "contact": "le voisin",
  "machine": { "cale": 15, "vitesse_xy": 600, "vitesse_trajet": 800 }
}
```

La carte garde le dernier mot sur les vitesses : elle ne dépasse jamais ses propres maximums (`$110` à `$112`).

## Ce qui n'est pas réglable

- La taille de l'écran : tout est dessiné pour 800 x 480.
- La langue : français.
- La machine en 3D : c'est toujours la même 3018, quelle que soit la vôtre. Elle est décorative ; « Horloge » et « Fixes » dans Paramètres la réduisent.
- Le sens des axes : l'écran suppose le Home en haut du Z et des positions machine négatives, comme GRBL le fait d'origine.
- Les étapes de la préparation et leurs règles de sécurité.
