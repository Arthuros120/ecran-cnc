# Préparer le Raspberry Pi

Le Raspberry Pi fait tourner gSender et l’écran. Il lui faut le système 64 bits avec bureau, le réseau de l’atelier et le petit écran tactile.

Comptez aussi un clavier et une souris pour la première installation, ou un autre ordinateur pour y accéder à distance.

## 1. Écrire la carte microSD

1. Sur un ordinateur, installez [Raspberry Pi Imager](https://www.raspberrypi.com/software/).
2. Choisissez votre modèle de Raspberry Pi, puis **Raspberry Pi OS (64-bit)**, la version avec bureau. N’en prenez pas une « Lite » : elle n’a pas de bureau.
3. Choisissez la carte microSD. Tout ce qu’elle contient sera effacé.
4. Dans la personnalisation, donnez un nom à la machine, créez votre utilisateur avec un vrai mot de passe et indiquez votre Wi-Fi. Activez SSH si vous voulez y accéder depuis un autre ordinateur.
5. Lancez l’écriture, puis mettez la carte dans le Pi.

## 2. Brancher le petit écran et démarrer

Branchez l’écran tactile, Pi éteint, en suivant la notice de l’écran. Laissez la CNC débranchée pour l’instant. Allumez le Pi : le bureau doit s’afficher et le tactile répondre.

## 3. Mettre à jour

Ouvrez un terminal sur le Pi :

```
sudo apt update
sudo apt full-upgrade
sudo reboot
```

## 4. Vérifier que tout convient

```
uname -m
echo $XDG_CURRENT_DESKTOP
wlr-randr
```

| Commande | Ce qu’il faut lire |
| --- | --- |
| `uname -m` | `aarch64` : le système est bien en 64 bits. |
| `echo $XDG_CURRENT_DESKTOP` | Un texte qui contient `labwc`. |
| `wlr-randr` | La liste des écrans. Repérez celui qui fait 800 × 480 et notez son nom, par exemple `DSI-1`. |

Tapez ces commandes dans le terminal du bureau, pas en SSH : les deux dernières n’y répondent pas.

## 5. Donner accès au port USB de la CNC

```
groups
```

Si `dialout` n’est pas dans la liste, ajoutez-vous à ce groupe, puis redémarrez :

```
sudo usermod -aG dialout $USER
sudo reboot
```

!!! attention "Restez sur le réseau de la maison"
    gSender commande la machine sans demander de mot de passe à ceux qui s’y connectent. N’ouvrez aucun port de votre box vers ce Raspberry Pi.
