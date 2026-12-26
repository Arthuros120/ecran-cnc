# Contribuer

Le projet est un prototype né pour une seule machine. Raconter un essai sur la vôtre l’aide autant qu’écrire du code.

## Raconter un essai, signaler, proposer

Ouvrez [un nouveau sujet sur GitHub](https://github.com/Arthuros120/ecran-cnc/issues/new/choose) et choisissez le formulaire qui convient :

- **J’ai essayé sur ma CNC** : ce qui marche, ce qui ne marche pas, sur quelle machine.
- **Quelque chose ne va pas** : ce que vous avez fait, ce que l’écran a montré.
- **Une idée** : le besoin d’abord, la solution ensuite.

Le journal de bord aide beaucoup : Paramètres, « Journal de bord », puis « Lire sur téléphone » pour le copier. Relisez-le avant de le publier : il contient des noms de fichiers.

Un problème qui permettrait à quelqu’un de commander la machine à votre insu se signale [en privé](https://github.com/Arthuros120/ecran-cnc/security/policy).

## Proposer un changement

1. Pour autre chose qu’une petite correction, ouvrez d’abord un sujet. On se met d’accord avant que vous y passiez du temps.
2. Faites une copie (« fork ») du dépôt et une branche.
3. Essayez votre changement avec [la fausse CNC](https://arthuros120.github.io/ecran-cnc/essayer.html).
4. Lancez les contrôles ci-dessous.
5. Ouvrez une pull request vers `main`, en suivant le modèle.

```
cargo fmt --all --check
cargo clippy --workspace --all-targets --features essai -- -D warnings
cargo test --workspace
cargo build --features essai && python3 outils/parcours.py target/debug/ecran-cnc
```

GitHub relance les mêmes contrôles sur chaque pull request. Pour un premier envoi, ils attendent un accord avant de démarrer.

## Qui valide

Pour l’instant, une seule personne valide et fusionne les pull requests : [Arthuros120](https://github.com/Arthuros120). Le projet commande une vraie machine, et chaque changement doit être compris par quelqu’un qui peut l’essayer. La réponse peut prendre quelques jours.

Les relectures des autres sont bienvenues, elles aident à décider.

## Ce qu’un changement doit respecter

- **gSender a toujours le dessus.** L’écran ne ferme jamais la connexion de la CNC et ne démarre rien sans un geste.
- **Une règle de sécurité vit dans le cœur** (`coeur/`), jamais seulement dans l’interface, et elle a son essai automatique. Voir [les règles de sécurité](https://github.com/Arthuros120/ecran-cnc/blob/main/docs/SECURITE.md).
- **Ce qui commande un trajet se maintient** 0,8 seconde. « Stop » agit au toucher.
- **Une seule chose à faire par écran**, en français simple, avec les couleurs et les boutons existants. Voir l’[identité graphique](https://arthuros120.github.io/ecran-cnc/identite.html).
- **Dites ce qui a été essayé** : démonstration, jumeau, vraie machine. « Pas essayé en vrai » est une bonne réponse.
- **Rien de personnel dans le dépôt** : ni adresse, ni mot de passe, ni nom de machine.

L’organisation du code est décrite dans [ARCHITECTURE.md](https://github.com/Arthuros120/ecran-cnc/blob/main/docs/ARCHITECTURE.md).

## Modifier ce site

Les guides sont des fichiers Markdown dans `site/guides/`. Pour les voir :

```
pip install -r site/requirements.txt
python3 site/construire.py
python3 -m http.server -d site/public
```

Le site se publie tout seul quand un changement arrive sur `main`.

## Licence

Le projet est sous licence [GPL-3.0 ou ultérieure](https://github.com/Arthuros120/ecran-cnc/blob/main/LICENSE). En proposant un changement, vous acceptez qu’il soit publié sous cette même licence, et vous confirmez en avoir le droit.

Si vous reprenez du code d’ailleurs, dites d’où il vient. Attention à celui de gSender : sa licence est la GPL version 3 seule, sans « ou ultérieure ». Parlez-en avant.

## Se parler

Restez courtois et supposez la bonne foi. Les attaques personnelles et les propos discriminatoires sont supprimés, et leur auteur peut être exclu.
