#!/bin/sh
# À lancer sur le Pi, dans la session du bureau (labwc), CNC au repos. Ne redémarre ni gSender ni le Pi.
# Usage : installer.sh [programme] [sortie du petit écran, par exemple DSI-1]
# Sans programme : la dernière version publiée est téléchargée. Sans sortie : l'écran de 800 x 480 est cherché.
set -e
DEPOT=${DEPOT:-Arthuros120/ecran-cnc}
PROG=$1; SORTIE=$2
ICI=$(dirname "$(readlink -f "$0")"); CIBLE="$HOME/ecran-cnc-v2"; RC="$HOME/.config/labwc/rc.xml"
if [ ! -f "$RC" ] && [ -f /etc/xdg/labwc/rc.xml ]; then
  # bureau jamais personnalisé : on part de la configuration d'origine du système
  mkdir -p "$(dirname "$RC")"; cp /etc/xdg/labwc/rc.xml "$RC"
fi
[ -f "$RC" ] || { echo "Pas de $RC : ce bureau n'est pas labwc (Raspberry Pi OS récent). Rien n'est installé."; exit 1; }
if [ -z "$SORTIE" ]; then
  SORTIE=$(wlr-randr 2>/dev/null | python3 -c '
import sys
sorties, nom = [], None
for l in sys.stdin:
    if l.strip() and not l[0].isspace():
        nom = l.split()[0]; sorties.append([nom, ""])
    elif nom and "current" in l:
        sorties[-1][1] = l.split()[0]
petits = [n for n, m in sorties if m == "800x480"]
choix = petits if len(petits) == 1 else [n for n, _ in sorties] if len(sorties) == 1 else []
print(choix[0] if choix else "")
') || true
  [ -n "$SORTIE" ] || { echo "Petit écran introuvable. Lancez « wlr-randr », puis : sh $0 \"$PROG\" <nom de la sortie>"; exit 1; }
  echo "Petit écran : $SORTIE"
fi
if [ -z "$PROG" ]; then
  [ "$(uname -m)" = aarch64 ] || { echo "Le programme publié est pour un Raspberry Pi 64 bits (aarch64), pas pour $(uname -m)."; exit 1; }
  PROG=$(mktemp -d)/ecran-cnc-linux-aarch64
  echo "Téléchargement de la dernière version…"
  curl -fL --retry 3 -o "$PROG" "https://github.com/$DEPOT/releases/latest/download/ecran-cnc-linux-aarch64"
fi
chmod +x "$PROG"; V=$("$PROG" --version)
mkdir -p "$CIBLE/versions/$V" "$HOME/.config/autostart"
cp "$PROG" "$CIBLE/versions/$V/ecran-cnc.tmp" && mv "$CIBLE/versions/$V/ecran-cnc.tmp" "$CIBLE/versions/$V/ecran-cnc"
cp "$ICI/lancer.sh" "$ICI/desinstaller.sh" "$CIBLE/"; chmod +x "$CIBLE"/*.sh
ln -sfn "versions/$V" "$CIBLE/actuel"
[ -e "$RC.avant-ecran-cnc-v2" ] || cp -p "$RC" "$RC.avant-ecran-cnc-v2"
python3 - "$RC" "$SORTIE" <<'P'
import re, sys, xml.dom.minidom as x
f, sortie = sys.argv[1:]; s = open(f, encoding='utf-8').read()
s = re.sub(r'\s*<!-- ecran-cnc-v2 -->.*?<!-- /ecran-cnc-v2 -->', '', s, flags=re.S)
r = f'''
  <!-- ecran-cnc-v2 --><windowRules><windowRule identifier="ecran-cnc" serverDecoration="no">
    <action name="MoveToOutput" output="{sortie}"/>
  </windowRule><windowRule title="Rouvrir*" identifier="ecran-cnc" skipTaskbar="no">
    <action name="MoveTo" x="552" y="404"/>
    <action name="ToggleAlwaysOnTop"/>
  </windowRule></windowRules><!-- /ecran-cnc-v2 -->
'''
fin = max(s.rfind('</labwc_config>'), s.rfind('</openbox_config>')); assert fin > 0
s = s[:fin].rstrip() + r + s[fin:]; x.parseString(s.encode()); open(f, 'w', encoding='utf-8').write(s)
P
# un seul écran à la fois : l'ancien est mis de côté, pas effacé
A="$HOME/.config/autostart/ecran-cnc.desktop"
[ -f "$A" ] && ! grep -q ecran-cnc-v2 "$A" && mv "$A" "$CIBLE/ancien-ecran-cnc.desktop"
printf '[Desktop Entry]\nType=Application\nName=Écran CNC\nIcon=ecran-cnc\nExec=%s/lancer.sh\n' "$CIBLE" > "$A"
labwc --reconfigure 2>/dev/null || true
echo "Version $V installée. Lancer maintenant : setsid $CIBLE/lancer.sh &"
