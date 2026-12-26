# Sécurité et limites

L’arrêt d’urgence de la machine reste la seule vraie sécurité. L’écran aide à ne pas se tromper ; il n’empêche pas un accident.

!!! danger "C’est un prototype"
    Il est fourni sans garantie. Vous restez responsable de votre machine et de ceux qui sont autour. Ne laissez jamais une CNC travailler sans surveillance.

## Ce que l’écran vérifie

- **Démarrer** demande un Home fait, toutes les étapes validées, un fichier chargé, et une profondeur et une largeur qui tiennent dans la course de la machine.
- **Pendant un usinage**, aucun déplacement, Home, palpage, zéro ou changement de fichier ne part.
- **Palper** demande un contact essayé au doigt juste avant.
- **Arrêter** freine jusqu’à l’arrêt avant de couper, pour garder la position.
- **Après une alarme en plein usinage**, l’envoi du fichier est arrêté avant le Home. Rien ne repart tout seul.

Ces règles sont appliquées au moment où la commande part, quel que soit l’écran affiché. Des essais automatiques les vérifient à chaque changement. La [liste complète, règle par règle](https://github.com/Arthuros120/ecran-cnc/blob/main/docs/SECURITE.md), est dans le dépôt.

## Ce que l’écran ne peut pas savoir

- L’épaisseur de la cale : si elle est mal réglée, la hauteur est fausse.
- La place des brides, et la fraise réellement montée.
- Les vitesses et les profondeurs de passe de votre fichier.
- Ce que fait quelqu’un d’autre dans gSender au même moment.
- Une position perdue parce qu’un moteur a sauté des pas.

## Ce qui a été essayé {#essais}

| | Vraie CNC | Simulation |
| --- | --- | --- |
| Écran 2.3 utilisé sur une LUNYEE 3018 Pro Ultra | oui, sans relevé fonction par fonction | oui |
| Versions 2.4.0 à 2.6.0 : journal, alarme en plein usinage, préparation gardée après un arrêt | **pas encore** | oui |
| Mesure des limites | **pas encore** | oui |
| Installation automatique et réglages pour une autre machine | **pas encore** | oui |
| Une autre CNC que celle du projet | **jamais** | |

Vous l’avez essayé ailleurs ? [Racontez-le](https://github.com/Arthuros120/ecran-cnc/issues/new/choose), même si ça n’a pas marché.

## Le réseau

- gSender n’a pas de mot de passe : qui est sur votre réseau peut commander la machine. Ne l’ouvrez pas sur Internet.
- L’écran contacte GitHub pour chercher les nouvelles versions. Il vérifie l’empreinte du fichier reçu avant de l’installer.
- La page du journal ne s’ouvre que pendant que son QR code est affiché. Elle ne commande rien.

Une faille de sécurité se signale [en privé](https://github.com/Arthuros120/ecran-cnc/security/policy), pas dans une discussion publique.
