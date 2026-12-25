#!/bin/sh
# Remet l'écran précédent et la configuration du bureau. N'efface aucun fichier.
D=$(dirname "$(readlink -f "$0")"); A="$HOME/.config/autostart/ecran-cnc.desktop"; RC="$HOME/.config/labwc/rc.xml"
pkill -f "$D/lancer.sh"; pkill -f "$D/actuel/ecran-cnc"
[ -f "$A" ] && mv "$A" "$D/desactive.desktop"
[ -f "$D/ancien-ecran-cnc.desktop" ] && mv "$D/ancien-ecran-cnc.desktop" "$A"
python3 - "$RC" <<'P'
import re, sys
s = open(sys.argv[1], encoding='utf-8').read()
open(sys.argv[1], 'w', encoding='utf-8').write(re.sub(r'\s*<!-- ecran-cnc-v2 -->.*?<!-- /ecran-cnc-v2 -->\s*', '\n', s, flags=re.S))
P
labwc --reconfigure 2>/dev/null || true
echo "Écran v2 désactivé."
