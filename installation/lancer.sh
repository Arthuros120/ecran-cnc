#!/bin/sh
# Lance l'écran et le relance s'il s'arrête. Priorité basse : gSender passe toujours avant.
# Après une mise à jour, le fichier `essai` existe. L'écran l'efface au bout de 15 s d'affichage ;
# s'il ne le fait pas, la version précédente revient et la mauvaise est mise de côté.
D=$(dirname "$(readlink -f "$0")")
cd "$D" || exit 1
renice -n 10 $$ >/dev/null 2>&1
trap 'kill "$APP" 2>/dev/null; exit 0' INT TERM
revenir() {
  [ -e essai ] && [ -L precedent ] || return 0
  echo "$(date '+%F %T') version $(cat essai) refusée, retour à $(readlink precedent)" >> journal.txt
  cp -P precedent actuel.tmp && mv -T actuel.tmp actuel && mv essai refusee
}
while :; do
  "$D/actuel/ecran-cnc" --kiosque ${OPTIONS:-} &
  APP=$!
  if [ -e essai ]; then
    n=0
    while [ -e essai ] && kill -0 "$APP" 2>/dev/null && [ $n -lt "${DELAI_ESSAI:-60}" ]; do sleep 1; n=$((n + 1)); done
    if [ -e essai ]; then kill "$APP" 2>/dev/null; wait "$APP"; revenir; continue; fi
  fi
  wait "$APP"
  [ $? -eq 42 ] || sleep 3   # 42 : l'écran demande lui-même à redémarrer sur sa nouvelle version
done
