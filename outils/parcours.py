#!/usr/bin/env python3
"""Essai de bout en bout : pilote l'écran en mode démonstration, sans machine ni gSender.

Le programme doit être compilé avec la fonction `essai`, qui ouvre le pilotage par l'entrée standard
(voir src/ui/essai.rs) :

    cargo build --features essai
    python3 outils/parcours.py target/debug/ecran-cnc

Sans écran (serveur, CI), le lancer dans un écran virtuel. Sous X11 il faut aussi la fonction `eframe/x11` :

    cargo build --features essai,eframe/x11
    xvfb-run -s "-screen 0 800x480x24" python3 outils/parcours.py target/debug/ecran-cnc

Le parcours suit une séance complète : Home, préparation, palpage, contour, usinage, pause, arrêt, puis les
pages annexes. Il s'arrête au premier écran inattendu et rend alors un code de sortie différent de zéro.
Avec `--journal fichier`, il écrit ce qu'il a vu (titres et boutons de chaque étape), pour comparer deux versions.
"""

import argparse
import json
import os
import queue
import subprocess
import sys
import tempfile
import threading
import time

GCODE = "G90 G21\nG0 X0 Y0 Z5\nG1 Z-1 F100\nG1 X30 F600\nG1 Y20\nG1 X0\nG1 Y0\nG0 Z5\nM30\n"
GCODE_2 = "G90 G21\nG0 X0 Y0 Z5\nG1 Z-2 F100\nG2 X0 Y0 I15 J0 F600\nG0 Z5\nM30\n"


class Ecran:
    def __init__(self, programme, journal):
        self.dossier = tempfile.mkdtemp(prefix="parcours-ecran-cnc-")
        os.makedirs(os.path.join(self.dossier, "gcode"))
        for nom, texte, age in [("carre.nc", GCODE, 60), ("rond.nc", GCODE_2, 3600)]:
            chemin = os.path.join(self.dossier, "gcode", nom)
            with open(chemin, "w") as f:
                f.write(texte)
            os.utime(chemin, (time.time() - age,) * 2)
        env = dict(os.environ, HOME=self.dossier, VEILLE_S="100000")
        env.pop("ENSEIGNE", None)
        env["CONFIGS_CNC"] = os.path.join(self.dossier, "configurations-cnc")
        env["PARAMETRES_ECRAN_CNC"] = os.path.join(self.dossier, "parametres.json")
        self.p = subprocess.Popen([programme, "--demo"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, env=env)
        self.lignes = queue.Queue()
        self.titre = None
        self.journal = journal
        threading.Thread(target=self._lire, daemon=True).start()

    def _lire(self):
        for ligne in self.p.stdout:
            self.lignes.put(ligne.rstrip("\n"))

    def _envoyer(self, commande, prefixes, delai=8.0):
        self.p.stdin.write(commande + "\n")
        self.p.stdin.flush()
        fin = time.time() + delai
        while time.time() < fin:
            try:
                ligne = self.lignes.get(timeout=0.1)
            except queue.Empty:
                if self.p.poll() is not None:
                    sys.exit(f"ÉCHEC : l'écran s'est arrêté (code {self.p.returncode}) pendant « {commande} »")
                continue
            if ligne.startswith("titre "):
                self.titre = ligne[6:]
            elif ligne.startswith(prefixes):
                return ligne
        sys.exit(f"ÉCHEC : pas de réponse à « {commande} »")

    def boutons(self):
        """Les boutons dessinés à l'instant : nom -> actif."""
        brut = json.loads(self._envoyer("liste", ("liste ",))[6:])
        return {b[0]: b[5] for b in brut if b[6] < 400}

    def attendre(self, quoi, condition, delai=20.0):
        fin = time.time() + delai
        while True:
            b = self.boutons()
            if condition(self.titre, b):
                return b
            if time.time() > fin:
                sys.exit(f"ÉCHEC : « {quoi} » jamais vu. Titre : {self.titre}. Boutons : {sorted(b.items())}")
            time.sleep(0.15)

    def voir(self, titre=None, bouton=None, actif=True, sans=None, delai=20.0):
        """Attend un titre, un bouton (actif ou non), ou la disparition d'un bouton."""

        def condition(t, b):
            return (titre is None or t == titre) and (bouton is None or b.get(bouton) == actif) and (sans is None or sans not in b)

        b = self.attendre(titre or bouton or f"sans {sans}", condition, delai)
        self.noter(f"vu {titre or ''} | {bouton or ''}", b)
        return b

    def noter(self, quoi, boutons):
        if self.journal:
            self.journal.write(f"{quoi}\n  titre : {self.titre}\n  boutons : {json.dumps(sorted(boutons.items()), ensure_ascii=False)}\n")

    def toucher(self, bouton, ms=None):
        """Un appui bref, ou un appui maintenu `ms` millisecondes."""
        self.voir(bouton=bouton)
        r = self._envoyer(f"tenir {bouton} {ms}" if ms else f"tap {bouton}", ("ok ", "absent "), delai=(ms or 0) / 1000 + 8)
        if not r.startswith("ok"):
            sys.exit(f"ÉCHEC : bouton « {bouton} » introuvable. Titre : {self.titre}")
        if self.journal:
            self.journal.write(f"appui {bouton}{' maintenu' if ms else ''}\n")

    def fermer(self):
        self.p.kill()


def parcours(e):
    e.voir(titre="Accueil", bouton="Préparer")
    # les trajets attendent le Home
    e.voir(bouton="Fraise en haut", actif=False)
    e.voir(bouton="Aller au zéro", actif=False)

    # --- préparation guidée ---
    e.toucher("Préparer")
    e.voir(titre="Faire le Home", bouton="Lancer le Home")
    e.toucher("Lancer le Home", 1000)
    e.voir(titre="Home en cours", bouton="Arrêter")
    e.voir(titre="Brider la pièce", bouton="C’est fait", delai=40)
    e.toucher("C’est fait")
    e.voir(titre="Zéro X et Y", bouton="Régler")
    e.toucher("Régler")
    e.voir(titre="Aller au coin de la pièce", bouton="Zéro ici")
    e.toucher("pas 10")
    e.toucher("X +")
    e.voir(bouton="Stop au centre")
    e.voir(sans="Stop au centre", bouton="Zéro ici")
    e.toucher("Zéro ici", 1000)
    e.voir(titre="Monter la fraise", bouton="C’est fait")
    e.toucher("C’est fait")
    # la démonstration ferme puis ouvre le contact toute seule
    e.voir(titre="Tester le contact")
    e.voir(titre="Palper le Z", bouton="Palper", delai=30)
    e.toucher("Palper", 1000)
    e.voir(titre="Palpage en cours")
    e.voir(titre="Tout retirer", bouton="C’est fait", delai=40)
    e.toucher("C’est fait")
    e.voir(titre="Tout est prêt", bouton="Démarrer")

    # --- contour, avec Stop en route, puis en entier ---
    e.toucher("Contour", 1000)
    e.voir(titre="Contour en cours", bouton="Stop")
    e.toucher("Stop")
    e.voir(titre="Tout est prêt", bouton="Contour", delai=30)
    e.toucher("Contour", 1000)
    e.voir(titre="Contour en cours", bouton="Stop")
    e.voir(titre="Tout est prêt", bouton="Démarrer", delai=90)

    # --- usinage : pause, reprise, arrêt ---
    e.toucher("Démarrer", 1000)
    e.voir(titre="Usinage en cours", bouton="Pause")
    e.toucher("Pause")
    e.voir(titre="En pause", bouton="Reprendre")
    e.toucher("Reprendre", 1000)
    e.voir(titre="Usinage en cours", bouton="Pause")
    e.toucher("Arrêter", 1000)
    # après un arrêt au repos, le Home, la pièce et le zéro sont gardés ; le palpage est proposé
    e.voir(titre="Accueil", bouton="Préparer", delai=30)
    e.voir(bouton="Fraise en haut")

    # --- changer de fichier pendant la préparation, puis refaire le palpage ---
    e.toucher("Préparer")
    e.voir(titre="Même fraise\u00a0?", bouton="Garder le palpage")
    e.toucher("Fichier")
    e.voir(titre="Choisir un fichier", bouton="Fichier 1")
    e.toucher("Fichier 1")
    e.voir(bouton="Charger")
    e.toucher("Charger")
    e.voir(titre="Même fraise\u00a0?", bouton="Refaire le palpage")
    e.toucher("Refaire le palpage")
    e.voir(titre="Monter la fraise")
    e.toucher("C’est fait")
    e.voir(titre="Palper le Z", bouton="Palper", delai=30)
    e.toucher("Palper", 1000)
    e.voir(titre="Tout retirer", bouton="C’est fait", delai=40)
    e.toucher("C’est fait")
    e.voir(titre="Tout est prêt", bouton="Fichier")

    # --- usinage jusqu'au bout ---
    e.toucher("Démarrer", 1000)
    e.voir(titre="Usinage en cours")
    e.voir(titre="Pièce terminée", bouton="Menu", delai=90)
    e.toucher("Menu")
    e.voir(titre="Accueil", bouton="Fraise en haut")

    # --- pièce suivante : même fraise, le palpage est gardé ---
    e.toucher("Préparer")
    e.voir(titre="Brider la pièce", bouton="C’est fait")
    e.toucher("C’est fait")
    e.toucher("Garder")
    e.voir(titre="Même fraise\u00a0?", bouton="Garder le palpage")
    e.toucher("Garder le palpage")
    e.voir(titre="Tout est prêt", bouton="Démarrer")
    e.toucher("Menu")
    e.voir(titre="Accueil", bouton="Fraise en haut")

    # --- trajets rapides ---
    e.toucher("Fraise en haut", 1000)
    e.voir(bouton="Stop")
    e.voir(sans="Stop", bouton="Aller au zéro", delai=40)
    e.toucher("Aller au zéro", 1000)
    e.voir(bouton="Stop")
    e.voir(sans="Stop", bouton="Aller au zéro", delai=40)

    # --- choisir un fichier : l'aperçu suit le fichier touché ; celui déjà chargé ne se recharge pas ---
    e.toucher("Fichiers")
    e.voir(titre="Choisir un fichier", bouton="Fichier 2")
    e.toucher("Fichier 2")
    e.voir(bouton="Charger")
    e.toucher("Fichier 1")
    e.voir(bouton="Charger", actif=False)
    e.toucher("Fichier 2")
    e.voir(bouton="Charger")
    e.toucher("Charger")
    e.voir(titre="Accueil")

    # --- pages annexes ---
    e.toucher("Configurations")
    e.voir(titre="Configurations", bouton="Enregistrer")
    e.toucher("Enregistrer")
    e.voir(bouton="Enregistrer 3 s", actif=False)
    e.toucher("J’ai vérifié")
    e.toucher("Enregistrer 3 s", 3300)
    e.voir(titre="Configurations", bouton="Version 1")
    e.toucher("Retour")
    e.toucher("Téléphone")
    e.voir(titre="Téléphone et tablette")
    e.toucher("Retour")
    e.toucher("Paramètres")
    e.voir(titre="Paramètres", bouton="Limites")
    e.toucher("Horloge")
    e.toucher("Machine 3D")
    e.toucher("Limites")
    e.voir(titre="Limites de la machine", bouton="X À la main")
    e.toucher("Retour")
    e.voir(titre="Accueil")
    e.toucher("Paramètres")
    e.toucher("Journal")
    e.voir(titre="Journal de bord", bouton="Anciens")
    e.toucher("Anciens")
    e.toucher("Récents")
    e.toucher("Sur téléphone")
    e.voir(titre="Journal de bord", bouton="Sur téléphone")
    e.toucher("Retour")
    e.voir(titre="Accueil")


def main():
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("programme", help="ecran-cnc compilé avec --features essai")
    a.add_argument("--journal", help="fichier où écrire ce qui a été vu")
    args = a.parse_args()
    journal = open(args.journal, "w") if args.journal else None
    e = Ecran(args.programme, journal)
    debut = time.time()
    try:
        parcours(e)
    finally:
        e.fermer()
        if journal:
            journal.close()
    print(f"Parcours complet réussi en {time.time() - debut:.0f} s.")


if __name__ == "__main__":
    main()
