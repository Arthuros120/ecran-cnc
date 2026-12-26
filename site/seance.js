// La séance de l'accueil : de vraies captures de l'écran, avancées comme sur la machine, d'un appui ou d'un appui tenu.
// Positions des boutons en pixels de l'écran de 800 x 480.
(() => {
  const TENIR = 800;
  const ETAPES = [
    { vue: "accueil", bouton: [440, 14, 336, 58], nom: "Exemple.nc", titre: "D’abord, le fichier", texte: "L’accueil montre la machine et sa position. Rien n’est lancé." },
    { vue: "fichiers", bouton: [416, 354, 340, 84], nom: "Charger", titre: "On voit ce qu’on charge", texte: "Le tracé et les dimensions s’affichent avant. Charger ne démarre rien." },
    { vue: "accueil", bouton: [40, 348, 368, 92], nom: "Préparer l’usinage", titre: "La préparation commence", texte: "Six étapes, toujours dans le même ordre." },
    { vue: "home", bouton: [280, 332, 480, 108], tenir: true, nom: "Lancer le Home", titre: "La machine cherche sa position", texte: "Ce bouton fait bouger la machine. Un appui par erreur ne suffit donc pas." },
    { vue: "home-en-cours", auto: 1800, titre: "Le Home est en cours", texte: "« Arrêter » occupe tout le côté de l’écran, facile à trouver." },
    { vue: "piece", bouton: [280, 332, 480, 108], nom: "C’est fait", titre: "À vous de brider la pièce", texte: "Une phrase et une image pour chaque geste à faire." },
    { vue: "roue", bouton: [480, 20, 148, 64], tenir: true, nom: "Zéro ici", titre: "La fraise va au coin", texte: "Huit directions, et trois distances par appui pour finir en douceur." },
    { vue: "contact", auto: 2200, titre: "Le contact se prouve", texte: "Tant que la cale n’a pas touché la fraise, l’écran refuse de palper." },
    { vue: "palper", bouton: [527, 332, 233, 108], tenir: true, nom: "Palper", titre: "La hauteur se mesure", texte: "La fraise descend jusqu’à la cale, remonte, puis recommence plus lentement." },
    { vue: "retirer", bouton: [280, 332, 480, 108], nom: "C’est fait", titre: "Plus rien sur la pièce", texte: "La pince et la cale s’enlèvent avant que la broche tourne." },
    { vue: "pret", bouton: [527, 332, 233, 108], tenir: true, nom: "Démarrer", titre: "Tout est coché", texte: "La profondeur du fichier tient dans la course de la machine. « Démarrer » se débloque." },
    { vue: "usinage", bouton: [548, 20, 228, 284], nom: "Pause", titre: "Vert : elle usine", texte: "Pause agit d’un simple toucher. C’est le plus gros bouton de l’écran." },
    { vue: "pause", bouton: [548, 20, 228, 284], tenir: true, nom: "Reprendre", titre: "Jaune : elle attend", texte: "La position est gardée. La broche, elle, peut encore tourner." },
    { vue: "terminee", bouton: [24, 328, 240, 128], nom: "Menu", titre: "La pièce est finie", texte: "Pour la suivante, le zéro et le palpage encore bons peuvent être gardés." },
  ];
  const $ = (id) => document.getElementById(id);
  const cadre = document.querySelector(".cadre");
  const image = $("vue");
  if (!cadre || !image) return;
  const calme = matchMedia("(prefers-reduced-motion: reduce)");
  const source = (v) => `images/seance/${v}.webp`;
  let numero = 0, minuteur = 0;

  const zone = document.createElement("button");
  zone.type = "button";
  zone.className = "zone";
  cadre.append(zone);

  // le cadre noir entoure l'image : la zone se place par rapport à l'image, quelle que soit la largeur
  function placer() {
    const b = ETAPES[numero].bouton;
    if (!b) return;
    const k = image.clientWidth / 800;
    Object.assign(zone.style, { left: `${image.offsetLeft + b[0] * k}px`, top: `${image.offsetTop + b[1] * k}px`, width: `${b[2] * k}px`, height: `${b[3] * k}px`, borderRadius: `${11 * k}px` });
  }

  function montrer(n) {
    clearTimeout(minuteur);
    zone.classList.remove("tenu");
    numero = n % ETAPES.length;
    const e = ETAPES[numero];
    image.src = source(e.vue);
    image.alt = `Écran « ${e.titre} »`;
    $("compte").textContent = `Étape ${numero + 1} sur ${ETAPES.length}`;
    $("etape").textContent = e.titre;
    $("explication").textContent = e.texte;
    zone.hidden = !e.bouton;
    if (e.bouton) {
      zone.setAttribute("aria-label", e.tenir ? `${e.nom}, maintenir appuyé` : e.nom);
      $("geste").textContent = e.tenir ? `Maintenez « ${e.nom} » sur l’écran` : `Touchez « ${e.nom} » sur l’écran`;
      placer();
    } else {
      $("geste").textContent = "La machine travaille…";
      minuteur = setTimeout(() => montrer(numero + 1), calme.matches ? e.auto * 2 : e.auto);
    }
    const suivante = ETAPES[numero + 1];
    if (suivante) new Image().src = source(suivante.vue);
  }

  function appuyer() {
    if (zone.classList.contains("tenu")) return;
    const e = ETAPES[numero];
    if (!e.tenir) return;
    zone.classList.add("tenu");
    minuteur = setTimeout(() => montrer(numero + 1), TENIR);
  }
  function lacher() {
    if (!zone.classList.contains("tenu")) return;
    clearTimeout(minuteur);
    zone.classList.remove("tenu");
    $("geste").textContent = `Trop court : maintenez « ${ETAPES[numero].nom} » 0,8 seconde`;
  }
  zone.addEventListener("pointerdown", (ev) => { parti = numero; if (ev.button === 0) appuyer(); });
  for (const t of ["pointerup", "pointerleave", "pointercancel", "blur"]) zone.addEventListener(t, lacher);
  zone.addEventListener("contextmenu", (ev) => ev.preventDefault());
  // l'étape où l'appui a commencé : relâcher après un appui tenu ne doit pas valider l'étape suivante
  let parti = null;
  zone.addEventListener("click", (ev) => {
    const e = ETAPES[numero], ici = parti === null || parti === numero;
    parti = null;
    if (!ici) return;
    if (!e.tenir) return montrer(numero + 1);
    // un lecteur d'écran déclenche un clic sans appui : il n'a pas de geste « tenir »
    if (ev.detail === 0 && !clavier) montrer(numero + 1);
  });
  let clavier = false;
  zone.addEventListener("keydown", (ev) => {
    if (ev.key !== " " && ev.key !== "Enter") return;
    if (ev.repeat) return ev.preventDefault();
    clavier = true;
    if (ETAPES[numero].tenir) { ev.preventDefault(); appuyer(); }
  });
  zone.addEventListener("keyup", (ev) => {
    if (ev.key !== " " && ev.key !== "Enter") return;
    if (zone.classList.contains("tenu")) ev.preventDefault();
    lacher();
    setTimeout(() => { clavier = false; });
  });
  new ResizeObserver(placer).observe(image);
  montrer(0);
})();
