# ZYN — Phase 0, addendum : recherche de noms et retour sur les compléments de Rom

**Statut : proposition Muse du 2026-12-23, à valider par Rom. Aucune
réservation, aucune publication, aucun dépôt distant, rien transmis à SubQ.**

Méthode de la recherche de noms : requêtes web du 2026-12-23 sur chaque
candidat (langage/interpréteur/compilateur, GitHub, crates.io, npm, PyPI,
GitLab, Codeberg, commande Linux, extension de fichier, domaines .dev/.io/
.org/.com, marque/entreprise). **Une absence de résultat n'est pas une preuve
de disponibilité** : les registres ne sont pas tous indexés, un nom peut être
pris sans être visible, et seule une recherche juridique (INPI/EUIPO/USPTO,
classes pertinentes) peut conclure sur les marques. Les prix de domaines cités
viennent d'un agrégateur tiers et datent de quelques jours.

---

## 1. Classement des noms

### Éliminés

- **VYN** — plusieurs langages actifs portent ce nom : un successeur de C++
  auto-hébergé (binaire `vyn`, extension `.vyn`), un langage à bytecode/VM,
  un langage de script Minecraft (`.vyn`). Collision frontale et multiple.
- **RYN** — framework .NET actif avec CLI `ryn` (`ryn new/dev/doctor`),
  paquets NuGet `Ryn`, et paquet PyPI `ryn` existant. Commande déjà occupée.
- **ZYK** — paquet PyPI exact `zyk` existant (wrappers d'API LLM, actif
  2024-2025), plus proximité phonétique avec le langage Zynk. Éliminable
  seulement si PyPI est jugé sans importance — je le déconseille.

### Classement des candidats restants

1. **ZYQ** (préférence exploratoire de Rom — je la confirme, avec réserves)
   - Aucun langage de programmation ZYQ trouvé ; aucune commande Linux,
     aucune extension `.zyq` connue.
   - Collisions réelles : paquet npm exact `zyq` pris mais inactif depuis
     ~6 ans (8 téléchargements/semaine) ; entreprise logicielle active
     **ZYQ.ai** (workflows documentaires de crédit commercial, Ann Arbor) —
     c'est le risque de confusion le plus sérieux, car même secteur logiciel ;
     marque USPTO « ZYQ » enregistrée mais en classe 12 (accessoires auto),
     éloignée du logiciel ; méthode de saisie de caractères chinois ZYQ
     (littérature 2005) ; initiales fréquentes dans les noms d'utilisateurs
     GitHub, ce qui pollue un peu la recherche.
   - Registres : npm pris (inactif), PyPI exact non trouvé, crates.io exact
     non confirmé par la recherche (à vérifier directement avant décision),
     GitLab/Codeberg aucun résultat exact.
   - Domaines 3 lettres : à considérer comme pris ou premium ; non vérifiés
     un par un pour ZYQ dans cette passe.
   - Prononciation à fixer officiellement : « zik » (cohérent SPYK) ou
     énonciation des lettres. Cohérence Ruraam/SPYK : excellente.
2. **RYQ**
   - Aucun langage trouvé ; R = Ruraam, cohérence d'écosystème forte.
   - npm exact `ryq` pris en version 0.0.0 (placeholder, 5 ans) ; PyPI et
     crates.io exacts non trouvés ; ligand chimique RYQ (sans importance).
   - Domaines : `.io/.com/.org/.net/.ai/.app` enregistrés, `.dev` annoncé
     disponible en premium (~107 $) par un agrégateur, `.info` disponible.
   - Prononciation moins évidente que ZYQ (« rik » à imposer).
3. **VYQ** (proposition Muse)
   - Aucun langage, paquet exact ou commande trouvés dans cette passe.
   - Domaines : `.com/.io/.org/.net/.ai/.cc/.co` enregistrés, `.dev` premium
     (~107 $), `.app` disponible selon agrégateur.
   - Proximité avec Vyn/Vyrn (langages récents) ; cohérence Ruraam faible.
4. **RYNT** (proposition Muse, 4 lettres comme SPYK)
   - Prononçable (« rint »), R de Ruraam, Y vocalique comme SPYK.
   - Aucun exact trouvé ; mais collision phonétique avec `rint`, linter Rust
     récent, et proximité visuelle avec `ryntar` (serveur de recherche Rust)
     et le framework Ryn. Extension `.rynt` plus longue.
5. **ZYP** — prononçable (« zip », mémorable) mais proximité écrasante avec
   zip/ZIPP (runtime polyglotte Rust actif) et Zypo (compilateur) ; recherche
   web saturée par l'archive zip.
6. **QYN** — propre dans les registres cherchés, mais imprononçable sans
   convention, et voisin de qryn (pile d'observabilité connue).
7. **ZYR** — marque d'agents IA active (ZYR AI / zyr-AGENT, modèles publiés
   en décembre 2026) ; à éviter.

Propositions Muse écartées après recherche : **ZYNT** (startup logicielle
polonaise financée en 2026, proximité Zynk/Zynth), **VYRA** (plusieurs
produits logiciels actifs, commande `vyra` déjà utilisée par un outil IA),
**ZYRA** (gestionnaire de versions existant, commande `zyra`).

**Recommandation** : ZYQ reste le meilleur candidat si Rom accepte trois
faits : npm exact indisponible (utiliser un scope `@ruraam/zyq` si besoin),
coexistence avec ZYQ.ai dans le logiciel (désambiguïsation permanente
« ZYQ by Ruraam Technologies »), et domaines courts probablement premium.
RYQ est le repli le plus cohérent avec Ruraam. Avant de figer : vérification
directe crates.io/PyPI/GitLab/Codeberg au moment de la création, et recherche
de marques INPI/EUIPO classes 9/42 si le projet vise une diffusion large.
Aucune de ces vérifications ne vaut garantie juridique.

---

## 2. Fonctions partielles : je propose le placeholder `_` plutôt que les sections

Les sections `(*2)`, `(+5)`, `(>2)`, `(^2)` sont séduisantes mais créent
trois problèmes :

- **Non-commutativité** : `(-2)` est-il `x-2`, ou le littéral `-2` entre
  parenthèses ? `(/2)` est-il `x/2` ? Et comment écrire `2-x` ou `100/x` ?
  Il faudrait des sections gauche/droite `(-2)` / `(2-)` à la Haskell, deux
  formes à apprendre, et `(-2)` reste ambigu hors contexte de pipeline.
- **Négation** : `(-_)` contre section ; `(!_)` pour le non logique.
- **Généralité** : une section ne compose pas (`x^2+1` impossible).

Proposition à mettre au corpus en concurrence directe :

```zyn
a|(_*2)
a|(_+5)
a|?(_>2)
a|(_^2)
a|(_^2+1)
a|(_%2==0)
```

Un caractère de plus que la section, mais position de l'argument toujours
explicite, aucune ambiguïté grammaticale, composition libre, et extension
naturelle : plusieurs `_` = fonction à plusieurs arguments, donc
`fold(_+_,a)` ou la réduction par placeholder. `zyn expand` déplie
`(_*2)` en `x->x*2`. Le corpus 0B mesurera caractères, tokens et taux de
génération correcte des trois formes : section, placeholder, lambda nommée.

## 3. Exécution en flux : oui, avec une distinction mémoire/temps

- Modèle interne : sources paresseuses (plages, lignes de fichier futures),
  transformations, puits (réduction, affichage, matérialisation explicite).
  Chaque opération de bibliothèque déclare sa classe mémoire : O(1), O(k),
  O(n) — publiée dans la documentation et affichée par `zyn expand`
  (le « plan » du pipeline : source → étapes → puits, points de
  matérialisation).
- **Borné en mémoire ne veut pas dire rapide** : `>+/(1..1000000000)` ne
  matérialisera rien, mais l'interpréteur de référence bouclera un milliard
  de fois. Une forme close (somme de suite arithmétique en i128 avec contrôle
  de dépassement final) est une optimisation possible plus tard, seulement
  si elle préserve résultat **et** erreur de dépassement de façon démontrable.
  Ne pas la promettre en phase 1.
- Arrêt anticipé comme primitives : `first`, `any`, `all`, `take(n)` —
  court-circuit garanti, y compris sur source infinie ou fichier.
- Types distincts : une plage est réitérable, un flux (fichier) est à
  consommation unique ; tenter de le relire est une erreur explicite, pas un
  vide silencieux. `len`, indexation, tri, inversion forcent la
  matérialisation et doivent le dire dans la documentation.
- Ordre observable : évaluation séquentielle de gauche à droite ; la fusion
  n'est autorisée que si résultats, erreurs (y compris leur position),
  effets de bord et non-terminaison sont préservés. Tests différentiels
  référence/optimisé obligatoires, et mode `--reference` pour déboguer.

## 4. Moteur embarquable : à concevoir dès la phase 1, sans l'intégrer

- Séparation stricte `core` (aucune E/S implicite, aucun état global mutable)
  et CLI (qui accorde les capacités). Instances indépendantes ; une instance
  n'est pas partagée entre threads en v1, plusieurs instances peuvent vivre
  en parallèle.
- Capacités refusées par défaut dans l'embarqué : fichiers, réseau,
  processus, horloge, aléa — accordées explicitement par l'hôte, par
  catégorie et si possible par périmètre (répertoire, liste de commandes).
  La CLI accorde tout, comme un langage de script classique ; un mode
  restreint CLI est possible plus tard.
- API Rust minimale esquissée : création d'instance avec configuration
  (limites mémoire/temps/fuel coopératif, capacités), évaluation d'une
  source ou d'un fichier, enregistrement de fonctions natives avec arité et
  effets déclarés, conversion de valeurs Rust ↔ langage pour les types de
  base et collections, erreurs structurées (code, position, message).
- Limites : fuel ou échéance vérifiés coopérativement dans la boucle
  d'exécution ; plafond d'allocation comptabilisé ; annulation propre.
  Aucun panic Rust ne doit traverser l'API publique.
- Choix structurant à trancher en spécification : comptage de références
  mono-thread (`Rc`, plus rapide, instance non `Send`) contre `Arc`
  (partageable, coût atomique). Proposition : `Rc` en v1, instance confinée
  à un thread, documenté ; réévaluer si un hôte réel exige le partage.
- Aucune intégration dans ULPM/URAAM/Omnish/BubbleOS avant validation de Rom.

## 5. `expand` et `compact`

- `expand` : transformation sémantiquement neutre, toujours disponible,
  montre aussi le plan de flux et les matérialisations (§3).
- `compact` : outil de **suggestion** ultérieur, jamais silencieux : il
  propose un diff, uniquement pour des motifs dont l'équivalence est
  démontrable (boucle de transformation/réduction sans `break`, sans effets
  de bord non prouvés, sans aliasing), avec les conditions de validité
  affichées. Hors périmètre phase 1, comme demandé.

## 6. Corrections et clarifications — je confirme les neuf points

1. **`f/a` est ambigu, c'est une erreur de mon analyse.** La grammaire doit
   trancher sans les types. Proposition : réduction préfixe réservée aux
   opérateurs (`+/a`, `*/a`) ; fonction quelconque par `fold(f,a)` ou forme
   pipeline à tester au corpus (`a|/f`). `max/a` disparaît au profit de
   `max(a)` en bibliothèque.
2. **`#{a=1}` entre en conflit avec les commentaires `#`.** Écarté.
   `{a=1,b=2}` : ambiguïté bloc/dictionnaire, surtout en retour de fonction
   et pour `{}` vide. `[a=1]` : confusion liste/dictionnaire. `{"a":1}` :
   familier pour les IA, mais réintroduit `:` — dans un contexte
   grammaticalement distinct de l'itération, ce qui est peut-être acceptable.
   À trancher au corpus entre `{a=1}`, `{"a":1}` et `[a=1]`, avec la question
   des clés dynamiques.
3. **`BTreeMap` donne l'ordre des clés, pas l'insertion** — correction
   acceptée. Dictionnaire ordonné par insertion = structure maison
   (vecteur d'entrées + index de hachage à graine fixe interne).
4. **`2,4..100`** : dans `[2,4..100]` et `f(2,4..100)`, la virgule sépare
   déjà. Proposition : la suite n'est reconnue que comme expression entière
   (affectation, source de pipeline/itération, retour) ; ailleurs,
   parenthèses obligatoires `f((2,4..100))`, `[(2,4..100)]`, avec diagnostic
   qui suggère la parenthèse. Alternative à tester : `2..100..2`.
5. **Fusion** : préservation de l'ordre observable des erreurs, y compris
   fonctions pures — intégré au §3, tests différentiels à l'appui.
6. **Fermetures et cycles** : capture par référence + comptage de références
   = cycles possibles (une fermeture stockée dans une variable qu'elle
   capture). Options à spécifier avec exemples : capture par valeur
   (instantané, casse les compteurs partagés), références faibles internes,
   collecteur traçant dès le départ (coût de conception élevé), ou limitation
   documentée avec détection. Proposition : décider en spécification, pas en
   implémentation ; pour un moteur embarquable longue durée, une fuite
   silencieuse est inacceptable à terme.
7. **Plages limites** à spécifier : vide (`1..0` = vide, pas d'erreur),
   descendante uniquement par suite explicite (`10,9..1`), pas nul interdit
   (`5,5..10` = erreur), bornes évaluées une seule fois, itération sûre près
   de `i64::MAX` (pas de dépassement du compteur), longueur calculée en
   arithmétique élargie avec erreur si elle dépasse les capacités.
8. **Aucune double évaluation** : ordre d'évaluation gauche→droite spécifié,
   chaque sous-expression évaluée une fois, y compris indexations composées
   (`a[f()]+=1`) et expansions de `compact`.
9. **Interpréteur arborescent vs Python/Lua** : je retire l'affirmation
   systématique. Un tree-walker Rust à emplacements résolus et vecteurs
   typés peut gagner sur certains profils et perdre sur du scalaire face à
   la VM à registres de Lua ou au Python adaptatif. Seules les mesures
   concluront, en phase 3.

## 7. Orientations phase 0A

Confirmées comme base de travail, avec les réserves ci-dessus : nom en
attente (§1), typage dynamique strict v1, indexation base 0, plages
inclusives, `2,4..100` en expérimentation corpus, dictionnaires après étude
grammaticale, `x->x^2` en expérimentation (en concurrence avec `_`),
spécification normative anglaise + traduction française synchronisée,
vectoriel dès la phase 1, interpréteur de référence fiable d'abord et
optimisations ensuite sous tests différentiels.

## 8. Idées d'innovation supplémentaires

- **Plan d'exécution lisible** : `zyn expand` affiche source, étapes, puits,
  classe mémoire et matérialisations — la concision devient auditable.
- **Mode référence garanti** : `--reference` exécute la sémantique de
  spécification sans optimisation ; tout écart avec le mode normal est un
  bug par définition.
- **Manifeste de capacités** optionnel en en-tête de script
  (`# requires: fs.read, process`) vérifié avant exécution — utile pour
  l'automatisation système et l'embarqué.
- **Corpus anti-hallucination** : mesurer combien de fois une IA importe les
  règles de Python/APL dans ZYQ/ZYN, et corriger la notation ou la
  documentation en conséquence.
