#!/usr/bin/env python3
"""Fabrique le site public dans `site/public/`, à partir des guides en Markdown.

    pip install -r site/requirements.txt
    python3 site/construire.py
    python3 -m http.server -d site/public

Une page = un fichier de `site/guides/`, plus `CONTRIBUTING.md` à la racine. L'ordre du menu est celui de `PAGES`.
Un lien interne cassé, une image absente ou un fichier sans titre arrête la fabrication.
"""

import html
import re
import shutil
import sys
from pathlib import Path

import markdown

ICI = Path(__file__).resolve().parent
RACINE = ICI.parent
SORTIE = ICI / "public"
DEPOT = "https://github.com/Arthuros120/ecran-cnc"
ADRESSE = "https://arthuros120.github.io/ecran-cnc/"

# (groupe, page, source, nom dans le menu)
PAGES = [
    ("Installer", "comment-ca-marche", ICI / "guides/comment-ca-marche.md", "Comment ça marche"),
    ("Installer", "raspberry-pi", ICI / "guides/raspberry-pi.md", "Préparer le Raspberry Pi"),
    ("Installer", "gsender", ICI / "guides/gsender.md", "Installer gSender"),
    ("Installer", "installer", ICI / "guides/installer.md", "Installer l’écran"),
    ("Installer", "utiliser", ICI / "guides/utiliser.md", "Usiner une pièce"),
    ("Aller plus loin", "essayer", ICI / "guides/essayer.md", "Essayer sans machine"),
    ("Aller plus loin", "securite", ICI / "guides/securite.md", "Sécurité et limites"),
    ("Aller plus loin", "contribuer", RACINE / "CONTRIBUTING.md", "Contribuer"),
    ("Aller plus loin", "identite", ICI / "guides/identite.md", "Identité graphique"),
]


def version():
    return re.search(r'^version = "([^"]+)"', (RACINE / "Cargo.toml").read_text("utf-8"), re.M)[1]


def remplir(modele, **valeurs):
    for cle, valeur in valeurs.items():
        modele = modele.replace("{{" + cle + "}}", valeur)
    reste = re.search(r"\{\{\w+\}\}", modele)
    if reste:
        sys.exit(f"Valeur manquante dans le modèle : {reste[0]}")
    return modele


def menu(ici):
    sortie, groupe = [], None
    for g, page, _, nom in PAGES:
        if g != groupe:
            sortie.append(("</ul>" if groupe else "") + f"<h2>{g}</h2><ul>")
            groupe = g
        courant = ' aria-current="page"' if page == ici else ""
        sortie.append(f'<li><a href="{page}.html"{courant}>{nom}</a></li>')
    return "".join(sortie) + "</ul>"


def suite(ici):
    """Le lien vers la page suivante, dans la suite « Installer » seulement."""
    noms = [p for p in PAGES if p[0] == "Installer"]
    for a, b in zip(noms, noms[1:]):
        if a[1] == ici:
            return f'<p class="suite"><span>Ensuite</span><a href="{b[1]}.html">{b[3]}</a></p>'
    return ""


def espaces(page):
    """Espaces insécables du français, dans le texte seulement (ni balises, ni code)."""
    morceaux = re.split(r"(<(?:pre|code|script|title)\b.*?</(?:pre|code|script|title)>|<[^>]+>)", page, flags=re.S)
    for i in range(0, len(morceaux), 2):
        t = re.sub(r"« ", "«\u00a0", morceaux[i])
        t = re.sub(r" ([»?!:;])", "\u00a0\\1", t)
        morceaux[i] = re.sub(r"(\d) (mm|secondes?|heures|%|bits|Go)\b", "\\1\u00a0\\2", t)
    return "".join(morceaux)


def convertir(source):
    texte = source.read_text("utf-8").replace("{{version}}", version())
    md = markdown.Markdown(extensions=["tables", "fenced_code", "admonition", "toc", "attr_list", "md_in_html"])
    corps = md.convert(texte)
    titre = re.search(r"<h1[^>]*>(.*?)</h1>", corps, re.S)
    if not titre:
        sys.exit(f"{source.name} : pas de titre « # »")
    premier = re.search(r"</h1>\s*<p>(.*?)</p>", corps, re.S)
    brut = lambda t: html.unescape(re.sub(r"<[^>]+>", "", t)).replace("\n", " ").strip()
    corps = corps.replace("<table>", '<div class="tableau" tabindex="0"><table>').replace("</table>", "</table></div>")
    return corps, brut(titre[1]), brut(premier[1]) if premier else ""


def verifier():
    fautes = []
    pages = {p.name: p.read_text("utf-8") for p in SORTIE.glob("*.html")}
    for nom, t in pages.items():
        for lien in re.findall(r'(?:href|src|poster)="([^"]+)"', t):
            if re.match(r"(https?:|mailto:|data:)", lien):
                continue
            chemin, _, ancre = lien.partition("#")
            cible = chemin or nom
            if not (SORTIE / cible).is_file():
                fautes.append(f"{nom} : {lien} n’existe pas")
            elif ancre and cible in pages and f'id="{ancre}"' not in pages[cible]:
                fautes.append(f"{nom} : ancre {lien} introuvable")
    if fautes:
        sys.exit("Liens cassés :\n" + "\n".join(fautes))
    return len(pages)


def main():
    shutil.rmtree(SORTIE, ignore_errors=True)
    SORTIE.mkdir()
    for d in ["images", "identite"]:
        shutil.copytree(ICI / d, SORTIE / d)
    shutil.copytree(RACINE / "polices", SORTIE / "polices")
    for f in ["style.css", "seance.js"]:
        shutil.copy(ICI / f, SORTIE / f)
    modele = (ICI / "modele.html").read_text("utf-8")
    commun = dict(version=version(), depot=DEPOT, adresse=ADRESSE)

    accueil = remplir((ICI / "accueil.html").read_text("utf-8"), version=version(), depot=DEPOT)
    description = "Un écran tactile de 800 × 480 qui se pose à côté de gSender et guide la préparation d’une CNC GRBL, étape par étape. Prototype libre, en Rust, pour Raspberry Pi."
    page = remplir(modele, titre="Écran CNC, un second écran pour gSender", description=description, page="", classe="accueil", contenu=accueil, **commun)
    (SORTIE / "index.html").write_text(espaces(page), "utf-8")

    for _, nom, source, _ in PAGES:
        corps, titre, resume = convertir(source)
        contenu = f'<div class="guide"><nav class="menu" aria-label="Guides">{menu(nom)}</nav><main id="contenu" class="texte">{corps}{suite(nom)}</main></div>'
        page = remplir(modele, titre=html.escape(titre) + " · Écran CNC", description=html.escape(resume, quote=True), page=nom + ".html", classe="page", contenu=contenu, **commun)
        (SORTIE / f"{nom}.html").write_text(espaces(page), "utf-8")
    print(f"{verifier()} pages dans {SORTIE}, liens internes vérifiés.")


if __name__ == "__main__":
    main()
