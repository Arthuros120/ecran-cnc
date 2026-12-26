# Règles de sécurité

L'arrêt d'urgence de la machine reste la seule vraie sécurité. Ce qui suit est ce que l'écran s'interdit.

Chaque règle est appliquée **dans le cœur**, au moment où la commande arrive, quel que soit l'écran affiché.
La colonne de droite donne l'essai qui la vérifie (`coeur/tests/commandes.rs`, ou `coeur/src/etat.rs`).
Ces essais tournent à chaque pull request.

| Règle | Essai |
| --- | --- |
| Rien ne part si aucune CNC n'est connectée | `sans_cnc_connectee_rien_ne_part` |
| Démarrer : seulement Home fait, toutes les étapes validées, fichier chargé, profondeur dans la course Z, largeur dans la course X et Y | `demarrer_seulement_quand_tout_est_pret` |
| Pendant un usinage : aucun déplacement, Home, palpage, zéro ni chargement de fichier | `rien_ne_bouge_pendant_un_usinage`, `un_fichier_ne_se_charge_pas_machine_occupee` |
| Fraise en haut, aller au zéro, contour : seulement après le Home | `trajets_seulement_apres_le_home` |
| Palper : seulement après un contact essayé au doigt | `palper_demande_un_contact_essaye` |
| Le palpage ne se valide pas à la main | `etapes_a_la_main` |
| Un palpage ne peut être gardé que s'il a réussi depuis le dernier Home, sans alarme depuis, et machine au repos | `palpage_garde_ou_refait` |
| Après un arrêt, le Home n'est gardé que si la carte n'est pas passée en alarme | `fin_et_arret`, `demarrage` |
| Contour refusé s'il sort de la course X ou Y | `contour_refuse_hors_course` |
| Stop freine d'abord jusqu'à l'arrêt, puis coupe : la position est gardée | `arreter_freine_avant_de_couper` |
| Pause seulement en usinage, reprise seulement en pause | `pause_et_reprise_a_leur_moment` |
| Home seulement au repos ou depuis une alarme | `home_depuis_le_repos_ou_une_alarme` |
| Après une alarme en plein usinage, l'envoi du fichier est arrêté avant le Home : rien ne repart tout seul | `home_depuis_le_repos_ou_une_alarme`, `arret_d_urgence_en_plein_usinage` (jumeau) |

## Dans l'interface

- Un bouton qui fait bouger la machine se maintient 0,8 s.
- Écrire une limite dans la carte demande une case cochée puis un appui de 3 s. Les réglages d'origine sont gardés
  dans `calibrage-en-cours.json` et remis si la mesure est interrompue.
- Stop est toujours à la même place pendant un mouvement.

## Ce que l'écran ne fait jamais

- Fermer la connexion de la CNC.
- Démarrer un fichier parce qu'on vient de le charger.
- Changer un réglage de la carte, sauf une limite mesurée et validée.
- Installer une mise à jour pendant un usinage ou une préparation.

## La page du journal

Pendant que le QR code du journal est affiché, l'écran écoute sur le port 8101 du réseau de la maison.
Cette page ne lit rien de ce qu'on lui envoie : elle rend toujours le texte du journal, et rien d'autre.
Elle se ferme dès qu'on quitte l'écran du journal.

## Limites connues

Ces règles sont vérifiées avec une machine simulée. Elles ne remplacent pas un essai sur la vraie CNC
après un changement du cœur.
