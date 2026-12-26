# Usiner une pièce

Une séance suit toujours le même ordre. L’écran coche chaque étape et garde « Démarrer » bloqué jusqu’à la dernière.

!!! danger "Avant de commencer"
    Portez des lunettes, vérifiez que l’arrêt d’urgence est à portée de main et restez à côté de la machine tant qu’elle travaille.

Un bouton marqué « Maintenir appuyé » se tient 0,8 seconde. Ce sont ceux qui lancent un vrai trajet. La roue de déplacement, elle, répond au simple toucher.

## 1. Choisir le fichier

Touchez le nom du fichier en haut de l’accueil. La liste montre les G-code du Raspberry Pi, les plus récents d’abord, avec le tracé et les dimensions. « Charger » le donne à gSender. Rien ne démarre.

![La liste des fichiers à gauche, le tracé et les dimensions de celui qui est choisi à droite.](images/seance/fichiers.webp)

## 2. Faire le Home

Touchez **Préparer l’usinage**, dégagez la machine, puis maintenez **Lancer le Home**. Le Z monte, puis X et Y vont chercher leurs capteurs. La machine connaît maintenant sa position.

## 3. Brider la pièce

Poussez la pièce contre la butée et serrez les brides. Vérifiez que la fraise ne passera pas dessus, puis touchez **C’est fait**.

## 4. Régler le zéro X et Y

Touchez **Régler**. Amenez la fraise au coin de la pièce avec la roue : choisissez la distance par appui, 0,1, 1 ou 10 mm, et finissez en petits pas. Maintenez **Zéro ici**.

![La roue à huit directions, les boutons du Z et la distance par appui.](images/seance/roue.webp)

Ce coin doit être le même que l’origine choisie dans votre logiciel de FAO.

Si la pièce suivante va contre la même butée, « Garder » reprend le zéro déjà réglé.

## 5. Monter la fraise et palper

1. Serrez la fraise et amenez-la 5 à 10 mm au-dessus de la pièce.
2. Mettez la pince sur la fraise, puis touchez la fraise avec la cale. L’écran attend de voir ce contact.
3. Écartez la cale, posez-la sur la pièce, juste sous la fraise.
4. Maintenez **Palper**. La fraise descend, touche, et recommence plus lentement.

![L’étape du palpage : la pince sur la fraise, la cale posée sur la pièce.](images/seance/palper.webp)

Si la descente continue alors que la fraise touche la cale, coupez avec l’arrêt d’urgence.

## 6. Tout retirer

Enlevez la pince et la cale. C’est l’étape à ne pas valider trop vite : la broche va tourner.

## 7. Voir le contour, puis démarrer

« Tout est prêt » compare la profondeur du fichier à ce que la machine peut descendre. Maintenez **Voir le contour** : la fraise, tout en haut, fait le tour de la zone. Rien ne doit être sur son passage.

![« Tout est prêt » : toutes les étapes cochées, la profondeur vérifiée, « Voir le contour » et « Démarrer ».](images/seance/pret.webp)

Maintenez **Démarrer**.

## Pendant l’usinage

- **Pause** agit tout de suite, d’un simple toucher. La broche peut continuer à tourner.
- **Arrêter** se maintient. La machine freine d’abord, pour ne pas perdre sa position.
- Après un arrêt au repos, le Home et le zéro sont gardés. L’écran demande « Même fraise ? » avant de reprendre l’ancien palpage. En cas de doute, refaites-le.

En cas de danger, n’utilisez pas l’écran : frappez l’arrêt d’urgence.

## Après une alarme

L’écran devient rouge et dit quoi faire, dans l’ordre. La position n’est plus sûre : le Home et le palpage sont à refaire.

## Les autres écrans

| Bouton | Ce qu’on y fait |
| --- | --- |
| **Déplacer** | Bouger la machine avec la roue. |
| **Fraise en haut**, **Aller au zéro** | Deux trajets prêts, après le Home. La fraise monte toujours d’abord. |
| **Téléphone** | Un QR code ouvre gSender sur un téléphone du même Wi-Fi. |
| **Configurations** | Garder des versions numérotées des réglages de la carte. Elles se remettent avec l’import de gSender. |
| **Paramètres** | Veille, mises à jour, limites, journal de bord, retour au bureau. |

## Mesurer les limites de la machine {#limites}

Paramètres, puis **Mesurer les limites**. L’écran mène un axe au bout, mesure la course et propose la limite avec une marge de 2 mm. Il écrit alors `$130`, `$131` ou `$132` dans la carte, après une case cochée et un appui de 3 secondes.

!!! attention "Essayé en simulation seulement"
    Cette mesure n’a pas encore été validée sur une vraie machine. Retirez la fraise, la pièce et les brides, et gardez la main sur l’arrêt d’urgence. Avant de choisir « Avec le capteur », assurez-vous qu’il y a bien un capteur au bout opposé au Home.
