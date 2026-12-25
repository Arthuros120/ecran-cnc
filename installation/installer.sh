#!/bin/sh
# À lancer sur le Pi, dans la session du bureau (labwc), CNC au repos. Ne redémarre ni gSender ni le Pi.
# Usage : installer.sh <programme> <sortie du petit écran, par exemple DSI-1>
set -e
PROG=${1:?"Donner le programme à installer"}
SORTIE=${2:?"Donner le nom de la sortie du petit écran (commande wlr-randr)"}
ICI=$(dirname "$(readlink -f "$0")"); CIBLE="$HOME/ecran-cnc-v2"; RC="$HOME/.config/labwc/rc.xml"
[ -f "$RC" ] || { echo "Pas de $RC : bureau différent de celui prévu, rien n'est installé."; exit 1; }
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
printf '[Desktop Entry]\nType=Application\nName=Écran CNC\nExec=%s/lancer.sh\n' "$CIBLE" > "$A"
labwc --reconfigure 2>/dev/null || true
echo "Version $V installée. Lancer maintenant : setsid $CIBLE/lancer.sh &"
