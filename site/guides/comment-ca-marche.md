# Comment ça marche

L’écran ne remplace pas gSender. Il s’y connecte, montre ce que fait la machine et n’envoie une commande que si elle est permise à ce moment-là.

## Qui fait quoi

| | Son travail |
| --- | --- |
| **La carte GRBL** | Elle fait tourner les moteurs et lit les capteurs. Elle est dans la CNC. |
| **gSender** | Il parle à la carte par le câble USB, garde le fichier et l’envoie ligne par ligne. Il tourne sur le Raspberry Pi. |
| **L’écran CNC** | Il lit l’état de la machine dans gSender et lui demande des actions. Il tourne sur le même Raspberry Pi, sur un petit écran tactile. |

L’écran est un client de gSender, comme le serait un téléphone. Les deux fonctionnent ensemble : un fichier chargé dans gSender apparaît sur l’écran, et inversement. Si l’écran s’arrête, l’usinage continue dans gSender.

!!! attention "Le choix de la séparation"
    Une panne de l’écran ne doit pas toucher à l’usinage. C’est pour ça que l’écran ne ferme jamais la connexion de la CNC et tourne avec une priorité plus basse que gSender.

## Ce qu’il vous faut

| Matériel ou logiciel | Précision |
| --- | --- |
| Raspberry Pi 4 ou plus récent | Le prototype tourne sur un Pi 4 avec 3 Go de mémoire. |
| Raspberry Pi OS 64 bits, avec bureau | L’écran s’appuie sur labwc, le bureau d’origine. |
| Écran tactile de 800 × 480 | Tout est dessiné pour cette taille. Le prototype utilise un écran branché sur la prise DSI. |
| De quoi voir gSender | Un autre écran, ou un bureau à distance. |
| gSender sur le même Pi | Le prototype est fait avec la version 1.6.6. |
| CNC avec une carte GRBL 1.1 | Branchée en USB. |
| Capteurs de fin de course | Le Home doit fonctionner (`$22=1`). |
| Palpeur | Une pince sur la fraise et une cale conductrice, sur l’entrée « probe » de la carte. |

!!! danger "Sans capteurs ou sans palpeur"
    La préparation guidée commence par un Home et finit par un palpage. Sans l’un des deux, elle ne peut pas aller au bout et « Démarrer » reste bloqué.

## Ce qui a vraiment été essayé

Une seule machine réelle, une LUNYEE 3018 Pro Ultra. La [page Sécurité et limites](securite.html#essais) dit ce qui a été vu sur cette machine et ce qui ne l’a été qu’en simulation.

Sur une autre machine, commencez par [la fausse CNC](essayer.html), puis faites le premier essai réel sans fraise ni pièce.
