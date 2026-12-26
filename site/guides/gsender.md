# Installer gSender

gSender est le logiciel libre de Sienci Labs qui pilote la CNC. Installez-le et faites marcher la machine avec lui seul avant d’ajouter l’écran.

## 1. Installer le paquet

1. Ouvrez [la page des versions de gSender](https://github.com/Sienci-Labs/gsender/releases) sur le Raspberry Pi.
2. Téléchargez le paquet `.deb` pour Raspberry Pi 64 bits (ARM 64 bits). Le prototype utilise la version 1.6.6.
3. Installez-le depuis le dossier où il a été téléchargé :

```
cd ~/Downloads
sudo apt install ./gSender*.deb
```

Le dossier peut s’appeler `Téléchargements` si votre système est en français. gSender apparaît ensuite dans le menu du bureau.

### Si gSender 1.6.6 ne se lance pas

Sur le prototype, le paquet ARM de la 1.6.6 contenait un module USB prévu pour un PC. Le lancement s’arrêtait sur « cannot open shared object file ». Seulement si vous voyez cette erreur, ce script met la version ARM du module à la place et garde l’original à côté :

```
cd /tmp
for d in /opt/gSender/resources/app.asar.unpacked/node_modules/@serialport/bindings-cpp \
         /opt/gSender/resources/app.asar.unpacked/node_modules/serialport/node_modules/@serialport/bindings-cpp; do
  v=$(grep -m1 '"version"' "$d/package.json" | cut -d'"' -f4)
  curl -fsSL -o bc-$v.tgz https://registry.npmjs.org/@serialport/bindings-cpp/-/bindings-cpp-$v.tgz
  mkdir -p bc-$v && tar -xzf bc-$v.tgz -C bc-$v
  arm=$(ls bc-$v/package/prebuilds/linux-arm64/*.node | grep -v musl | head -1)
  sudo cp -n "$d/build/Release/bindings.node" "$d/build/Release/bindings.node.x64.bak"
  sudo cp "$arm" "$d/build/Release/bindings.node"
  sudo mkdir -p "$d/prebuilds/linux-arm64" && sudo cp "$arm" "$d/prebuilds/linux-arm64/"
done
```

Il est à refaire si vous réinstallez cette version.

## 2. Connecter la CNC

Débranchez le boîtier de commande de la CNC s’il y en a un, branchez le câble USB au Pi et allumez la machine. Dans gSender, choisissez le port de la machine, souvent `/dev/ttyUSB0`, avec le firmware Grbl à 115200 bauds.

!!! attention "Choisissez un profil neutre"
    Prenez un profil générique ou celui de votre machine. Ne restaurez pas les réglages d’usine de gSender et ne mettez pas à jour le firmware depuis gSender sans être certain que le profil correspond : cela peut remplacer les réglages de votre carte.

## 3. Vérifier les réglages de la carte

Notez d’abord vos réglages actuels, ou exportez-les. Tapez `$$` dans la console de gSender pour les lire.

| Réglage | Ce qu’il faut |
| --- | --- |
| `$22` | `1` : le Home est activé. |
| `$130`, `$131`, `$132` | Les vraies courses X, Y et Z de votre machine, en mm. L’écran s’en sert pour refuser un fichier qui n’y tient pas. |
| `$20` | `1`, une fois les courses justes : la carte refuse d’elle-même d’en sortir. |
| `$30` | La vitesse maximale de votre broche. |

Ne copiez pas les valeurs d’une autre machine. L’écran peut [mesurer les courses](utiliser.html#limites) plus tard.

Avant de continuer, faites un Home, déplacez chaque axe dans les deux sens et vérifiez que l’arrêt d’urgence coupe bien.

## 4. Régler le palpeur dans gSender

Entrez l’épaisseur réelle de votre cale dans les réglages de palpage. Une valeur fausse décale toute la pièce en hauteur : une cale de 1,6 mm déclarée à 15 mm met le zéro 13,4 mm trop bas.

L’écran a son propre réglage d’épaisseur pour ses palpages. [Donnez la même valeur aux deux](installer.html#reglages).

## 5. Autoriser l’accès par le réseau

L’écran rejoint gSender par son adresse sur le réseau local. Dans gSender, sur le Pi :

1. Touchez l’icône de téléphone, en haut à droite.
2. Activez **Enable Wireless Control**.
3. Gardez l’adresse du Raspberry Pi et le port `8000`, puis enregistrez. gSender redémarre.

Pour vérifier, ouvrez `http://ADRESSE-DU-PI:8000` dans un navigateur du même réseau : gSender doit s’afficher.

!!! danger "Pas de mot de passe"
    Toute personne sur votre réseau local peut alors commander la machine. Ne donnez pas accès à ce port depuis Internet, et gardez les invités sur un autre Wi-Fi.

La [documentation de Sienci Labs](https://resources.sienci.com/view/gs-wireless-control/) montre ces écrans en anglais.

## 6. Lancer gSender avec le bureau

Trouvez le nom du raccourci :

```
ls /usr/share/applications | grep -i gsender
```

Copiez-le dans le démarrage automatique, en remplaçant le nom si le vôtre diffère :

```
mkdir -p ~/.config/autostart
cp /usr/share/applications/gsender.desktop ~/.config/autostart/
```
