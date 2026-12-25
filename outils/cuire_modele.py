#!/usr/bin/env python3
"""Cuit le modèle CAO (export JSON « --built » de l'artefact 3D Builds) en src/trois_d/cnc.bin, lu par modele.rs.

Usage : cuire_modele.py modele.json groupes.json src/trois_d/cnc.bin
Une maille par couple (groupe mobile, matière) : peu d'appels de dessin, donc léger pour le Pi.
Format, petit-boutiste : u32 nombre de mailles, puis pour chacune u8 groupe, u8 matière, u32 sommets, u32 indices,
les sommets (3 x i16 en 1/50 mm, 2 x i8 normale octaédrique) et les indices (u16).
"""
import base64, json, struct, sys
import numpy as np

GROUPES = ["fixe", "table", "x", "z", "tour", "ecran"]
# matières, dans l'ordre de modele.rs
CUIVRE, ALU, ACIER, NOIR, VIS, MOTEUR, JAUNE, ROUGE, BLANC, VITRE, FRAISE, VERT, BLEU, PLASTIQUE = range(14)
MATIERE = dict(barres=CUIVRE, flancs=CUIVRE, equerre=CUIVRE, platine_x=CUIVRE, chariot_z=CUIVRE, collier=CUIVRE,
    vis_meres=VIS, vis_z=VIS, rails=ACIER, axes_y=ACIER, axes_z=ACIER, visserie=ACIER, vis_collier=ACIER, entretoises=ACIER,
    mandrin=ACIER, visserie_ecran=ACIER, prises=ACIER, moteurs_xy=MOTEUR, moteur_z=MOTEUR, broche=MOTEUR, ecrou_er11=NOIR,
    boutons_moletes=NOIR, panneau=NOIR, capteurs=NOIR, capteurs_z=NOIR, bac=NOIR, boitier_urgence=NOIR, patins_x=NOIR,
    camera=NOIR, puces=NOIR, carte_commande=NOIR, touches_jaunes=JAUNE, touches_rouges=ROUGE, champignon=ROUGE,
    fleches_urgence=BLANC, ruban_led=BLANC, image_claire=BLANC, ecran_commande=VITRE, dalle=VITRE, fraise=FRAISE,
    raspberry=VERT, image_ecran=BLEU, cadre_ecran=PLASTIQUE, bras_camera=PLASTIQUE, pied_ecran=PLASTIQUE, pattes_ecran=PLASTIQUE)
# pièces cachées par d'autres : inutile de les dessiner
SANS = {"ecrou_x"}
# le petit écran n'est pas affiché dans l'application
SANS_GROUPE = {"ecran"}

def octa(n):
    n = n / np.abs(n).sum(1, keepdims=True)
    p = n[:, :2].copy()
    b = n[:, 2] < 0
    p[b] = (1 - np.abs(n[b][:, 1::-1])) * np.where(n[b][:, :2] >= 0, 1, -1)
    return np.round(p * 127).astype("i1")

def main(modele, groupes, sortie):
    ou = {p: g for g, l in json.load(open(groupes)).items() for p in l}
    m = json.load(open(modele))
    mailles = {}
    for b in m["bodies"]:
        nom = b["file"].split(".")[0]
        if nom in SANS or ou[nom] in SANS_GROUPE:
            continue
        s = m["shapes"][b["shape"]]
        lire = lambda k, t: np.frombuffer(base64.b64decode(s[k]), t).reshape(-1, 3)
        p, n, f = lire("positions", "<f4"), lire("normals", "<f4"), lire("indices", "<u4")
        # CAO : X droite, Y fond, Z haut. Écran : X droite, Y haut, Z avant, origine sous le milieu de la machine.
        ecran = ou[nom] == "ecran"
        ox, oy = (-385, 45) if ecran else (0, 165)
        p = np.stack([p[:, 0] - ox, p[:, 2] - 4, oy - p[:, 1]], 1)
        n = np.stack([n[:, 0], n[:, 2], -n[:, 1]], 1)
        mailles.setdefault((GROUPES.index(ou[nom]), MATIERE.get(nom, ALU)), []).append((p, n, f))
    total = 0
    with open(sortie, "wb") as o:
        o.write(struct.pack("<I", len(mailles)))
        for (g, t), l in sorted(mailles.items()):
            v, f, base = [], [], 0
            for p, n, i in l:
                a = np.zeros(len(p), dtype=[("p", "<i2", 3), ("n", "i1", 2)])
                a["p"], a["n"] = np.round(p * 50), octa(n)
                u, r = np.unique(a, return_inverse=True)
                i = r.reshape(-1)[i]
                i = i[(i[:, 0] != i[:, 1]) & (i[:, 1] != i[:, 2]) & (i[:, 0] != i[:, 2])]
                v.append(u); f.append(i + base); base += len(u)
            v, f = np.concatenate(v), np.concatenate(f)
            assert len(v) < 65536
            o.write(struct.pack("<BBII", g, t, len(v), f.size) + v.tobytes() + f.astype("<u2").tobytes())
            total += len(f)
            print(f"{GROUPES[g]:6} matière {t:2} : {len(f):5} triangles")
    print(f"{len(mailles)} mailles, {total} triangles")

main(*sys.argv[1:])
