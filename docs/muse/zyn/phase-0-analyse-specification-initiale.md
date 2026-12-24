# ZYN — Phase 0 : analyse critique et spécification initiale

**Statut : proposition Muse du 2026-12-23, à valider par Rom. Rien n'est figé,
rien n'a été transmis à SubQ, aucun dépôt distant n'a été créé.**

- Projet : ZYN, langage indépendant de Ruraam Technologies
- Slogan : *Write less. Run fast.*
- Indépendance : aucune modification de SPYK ni des autres projets Ruraam
- Règle de Rom : construire d'abord le langage, les benchmarks ensuite ;
  tests fonctionnels dès le premier code ; aucune promesse de performances
  sans mesures réelles

---

## 1. Verdict d'ensemble

L'idée est forte, à condition de la formuler correctement. Le vrai concept
n'est pas « écrire moins de caractères » : c'est **la compression sémantique**.

> Chaque construction courte de ZYN doit soit supprimer du bruit syntaxique,
> soit donner au moteur une information d'optimisation qu'une boucle
> élément par élément ne lui donne pas. Sinon, elle est rejetée.

C'est ce critère qui sépare ZYN d'un langage de golf (code-golf) et qui relie
les deux moitiés du slogan : on écrit moins **parce que** le moteur voit
l'opération entière (plage paresseuse, transformation, filtre, réduction) et
peut l'exécuter comme un noyau primitif fusionné, sans allocations
intermédiaires. `>+/(2,4..100)^2` n'est pas seulement court : c'est un
programme dont l'intention complète tient en un nœud d'AST que l'interpréteur
peut exécuter en une seule passe sur une plage jamais matérialisée.

Trois dangers principaux, par ordre de gravité :

1. **Confondre caractères et tokens.** Les tokenizers BPE des IA ne comptent
   pas les caractères. Une suite dense de symboles inhabituelle peut coûter
   autant de tokens qu'un mot-clé courant (`sum`, `for`, `in` sont souvent un
   seul token) tout en étant plus difficile à générer correctement. L'objectif
   réel est : tokens consommés **+ taux d'erreur de génération** + lisibilité.
   Cela se mesure sur un corpus, cela ne se devine pas.
2. **Promettre « Run fast » avec un interpréteur arborescent scalaire.** Un
   tree-walking interpreter perdra toujours contre Python/Lua sur des boucles
   scalaires. La performance de ZYN doit venir des opérations de collection
   primitives et fusionnées, puis d'une VM à bytecode en phase 3. Le slogan
   doit être borné honnêtement : rapide pour les charges vectorielles,
   données et scripts ; pas « plus rapide que C ».
3. **Laisser « typage automatique, strict et déterministe » ambigu.** Il faut
   trancher entre typage dynamique strict, inférence statique et typage
   graduel, car ce choix conditionne le REPL, les collections hétérogènes,
   les diagnostics et la performance. Proposition en §5.

---

## 2. Collision de nom — décision à prendre avant tout le reste

Vérifié le 2026-12-23 :

- Un **langage « Zyn » interprété, écrit en C**, a été publié le 2026-12-13
  (dépôt `redbluezin/Zyn`, syntaxe à base de deux-points, classes, REPL,
  gestionnaire de paquets). Même nom, même catégorie de produit.
- La **crate Rust `zyn`** existe sur crates.io (cadre de macros procédurales,
  v0.5.4) : le nom de crate `zyn` et probablement `zyn-core` sont pris.
- Le projet **Zyntax** utilise déjà l'extension **`.zyn`** pour ses fichiers
  de grammaire.
- « ZYN » est aussi une marque grand public de sachets de nicotine
  (Swedish Match / PMI), ce qui polluera durablement les résultats de
  recherche et pose une question de marque si le projet grandit.

Ce n'est pas rédhibitoire — `Ruraam/ZYN` reste distinct — mais continuer en
connaissance de cause ou renommer maintenant (coût quasi nul en phase 0,
coût énorme après publication) est une décision de Rom, à prendre avant la
création du dépôt. Si le nom est conservé, prévoir dès le départ :
crates `ruraam-zyn` / binaire `zyn`, documentation qui désambiguïse
(« ZYN by Ruraam Technologies »), et aucune revendication d'antériorité.

---

## 3. Contradictions et tensions de la vision

### 3.1 Concision vs lisibilité vs tokens IA

Trois objectifs distincts, parfois opposés :

- moins de **caractères** (frappe humaine) ;
- moins de **tokens** (coût IA) ;
- moins d'**erreurs** (humaines et IA) et relecture facile.

Un symbole unique gagne sur le premier, pas toujours sur les deux autres.
Exemple : `+/a` (3 caractères) contre `sum(a)` (6). Pour un tokenizer BPE,
`sum` + `(` + `a` + `)` peut valoir autant que `+/` + `a`, et une IA connaît
déjà `sum`. En revanche `+/` est **générique** : `*/a`, `max/a`, `f/a` pour
toute fonction binaire — c'est cette généralité, pas l'économie de 3
caractères, qui justifie la notation.

**Règle proposée** : toute notation dense doit passer trois tests sur le
corpus de référence (§10) : caractères, tokens sur plusieurs tokenizers, et
taux de génération correcte par des IA à qui on donne la spécification.
Une notation qui ne gagne que sur les caractères est rejetée.

### 3.2 Interprété immédiat vs performant

« Exécution immédiate sans compilation préalable » et « performant » ne sont
compatibles que si la sémantique expose des opérations entières au moteur
(§7). Corollaire : les boucles scalaires explicites resteront le chemin lent
en phase 1–2 ; la documentation doit le dire et guider vers les formes
vectorielles. La VM à bytecode (phase 3) réduira l'écart scalaire ; un JIT
n'est pas dans le périmètre et ne doit pas être promis.

### 3.3 Vectoriel (APL) vs langage général

Le modèle tableau d'APL/BQN est puissant mais sa généralité (rang,
broadcasting multidimensionnel, trains de fonctions) est exactement ce qui
le rend cryptique. ZYN doit prendre la **mécanique** (opérations primitives
sur collections, réduction, map, filtre, masques) sans prendre le **modèle
mental complet** : listes 1D d'abord, broadcasting limité et explicite
(scalaire ↔ liste, liste ↔ liste de même longueur, erreur sinon — pas de
recyclage à la R, pas de broadcasting matriciel implicite en v1).

### 3.4 ASCII d'abord vs symboles

Le clavier ASCII offre ~30 symboles, dont la plupart ont déjà un sens
attendu par les IA (`>` comparaison, `|` ou binaire, `/` division, `:`
tranche/dictionnaire/annotation, `@` décorateur/matmul, `^` xor en C/Python
mais puissance en maths). Chaque réaffectation crée un **faux ami** : l'IA
importera le sens de Python/C. Il faut donc un budget de faux amis :
chaque symbole réaffecté doit être documenté, testé dans le corpus
anti-hallucination, et justifié par un gain réel. `^` = puissance est un bon
pari (sens mathématique, Excel, Lua ; le xor passe en fonction `xor(a,b)` ou
opérateur ultérieur). `>` en tête d'instruction pour afficher est défendable
si la grammaire le rend impossible à confondre (§4.1).

### 3.5 Déterminisme vs parallélisme et flottants

« Déterministe » engage plus qu'il n'y paraît :

- ordre d'itération des dictionnaires : ordre d'insertion, garanti ;
  `HashMap` std avec graine aléatoire est donc exclu tel quel pour les dicts
  exposés (utiliser une structure ordonnée maison ou `BTreeMap` selon la
  sémantique choisie) ;
- réductions flottantes parallèles : l'addition flottante n'est pas
  associative ; un parallélisme naïf rend le résultat dépendant du nombre de
  cœurs. Si parallélisme il y a, découpage fixe indépendant du matériel ;
- tri stable garanti ; formatage des flottants identique sur toutes les
  architectures ; pas d'horloge ni d'aléa implicites dans le cœur.

### 3.6 ARMv7 et « Rust stable, std seulement »

- ARMv7 : cibles Rust de tier 2 (`armv7-unknown-linux-gnueabihf`,
  `armv7-linux-androideabi`) ; `usize` 32 bits, `i64`/`f64` émulés ou plus
  lents selon le matériel, NEON non garanti sur tout ARMv7. Le code ne doit
  supposer ni 64 bits ni SIMD ; CI de compilation croisée dès la phase 1,
  exécution réelle quand du matériel est disponible, et ne jamais annoncer
  « supporté » sur la seule compilation.
- Zéro dépendance : le REPL n'aura pas d'édition de ligne riche sans crate
  externe (lecture ligne par ligne via std en phase 1, c'est acceptable et
  honnête) ; pas de regex, pas de JSON, pas de TLS dans la stdlib initiale.
  Chaque dépendance future passe par une justification écrite.

### 3.7 Documentation bilingue

Maintenir deux spécifications normatives garantit leur divergence.
Proposition : **spécification normative en anglais**, traduction française
marquée non normative et synchronisée à chaque version ; exemples et corpus
communs aux deux. (Décision de Rom : l'inverse est défendable tant qu'une
seule version fait foi.)

---

## 4. Ambiguïtés des exemples exploratoires, et résolutions proposées

### 4.1 `>x` — affichage ou comparaison ?

Résolution : `>` n'est l'opérateur d'émission **qu'en tête d'instruction**.
Partout ailleurs, c'est la comparaison. `>a>b` affiche le booléen `a>b` ;
`a>b` seul est une expression. L'émission est une instruction, pas une
expression : on ne peut pas écrire `y=>x`. Ajoute un saut de ligne ; affiche
les chaînes sans guillemets, les autres valeurs en forme de débogage stable.
`>a,b` affiche plusieurs valeurs séparées par une espace (à confirmer).

Risque résiduel : `x>0` en tête de ligne dans un bloc conditionnel d'une
ligne. La grammaire tranche par position, le formateur canonique rend la
chose visible. À tester dans le corpus IA.

### 4.2 `i:1..10 >i` — le deux-points surchargé

Dans les exemples, `:` sert à la fois à lier la variable de boucle
(`i:1..10`) et au pas (`2..100:2`). S'y ajouteraient dictionnaires
(`{"a":1}`), annotations de type, tranches, ternaire. C'est trop.

Proposition : **réserver `:` à l'itération** (« i parcourt … ») et changer la
notation du pas pour une forme mathématique lisible :

```zyn
i:1..10 >i          # i parcourt 1 à 10 inclus
i:2,4..100 >i       # suite arithmétique : 2, 4, …, 100
>+/(2,4..100)^2     # somme des carrés des pairs
```

`2,4..100` se lit « 2, 4, jusqu'à 100 » : le pas est déduit des deux
premiers termes, comme en notation mathématique. Descendant : `10,9..1`.
Pas de flottants dans les plages (erreurs d'accumulation) : entiers
uniquement, plage paresseuse jamais matérialisée sauf demande explicite.

Conséquences : le dictionnaire utilise une autre forme (§4.6), pas
d'annotations `x:type` en v1, le ternaire utilise une autre forme (§4.7),
les tranches utilisent des plages (`a[1..3]`).

Alternative écartée : `2..100:2` conservé et boucle en `i@1..10` — `@` est un
faux ami (décorateur Python, matmul) et se lit moins bien que `:`.

### 4.3 `>+/a` — réduction

`op/` en préfixe = réduction par l'opérateur binaire `op` : `+/a` somme,
`*/a` produit, `max/a` maximum, `f/a` réduction par fonction utilisateur.
Le lexer reconnaît `+/`, `*/` etc. comme jetons composés en position
préfixe ; `a/b` reste la division. Cas vide : `+/[]` = 0, `*/[]` = 1
(éléments neutres définis par opérateur) ; `max/[]` = erreur explicite.
Formes nommées `sum(a)`, `prod(a)` fournies en bibliothèque pour la
lisibilité — le formateur canonique ne réécrit pas l'une en l'autre.

### 4.4 `>(1..10)|f` — pipe, map ou application ?

Ambiguïté centrale : si `f` prend un scalaire, `|` mappe ; si `f` prend une
liste, `|` applique. Décider selon le corps de `f` serait de la magie non
déterministe en apparence.

Résolution nette : **`a|f` est toujours un map élément par élément** ;
l'application à la collection entière s'écrit `f(a)`. Le pipe enchaîne :
`a|f|g`. Filtre : `a|?p` (garde les éléments où `p` est vrai). Réduction en
fin de chaîne : `a|f|+/` ou `+/(a|f)` — une seule forme canonique à choisir
au corpus. Les fonctions scalaires ne sont **pas** auto-vectorisées par
l'appel direct : `f([1,2])` passe la liste à `f`, point. En revanche les
**opérateurs** arithmétiques et de comparaison sont vectorisés
(`[1,2,3]^2`, `a>2` donne une liste de booléens, `a[a>2]` filtre par
masque). Cette asymétrie opérateurs/fonctions est simple à énoncer :
« les opérateurs s'appliquent élément par élément, les fonctions reçoivent
ce qu'on leur donne, `|` mappe ».

### 4.5 `add(a,b)=a+b` — définition de fonction

Notation mathématique conservée : c'est l'identité la plus lisible de ZYN.
À spécifier : corps multi-instructions entre accolades avec dernière
expression comme valeur de retour, `return` pour sortie anticipée,
récursion autorisée, arité stricte, redéfinition (autorisée au REPL,
avertissement dans un fichier), fermetures (capture par référence ou par
valeur : à trancher, proposition capture par référence des variables
locales, documentée), pas de surcharge, arguments nommés et valeurs par
défaut en phase 2 seulement si le corpus les réclame. Fonction anonyme :
`x->x^2` pour les usages ponctuels (`a|x->x+1`) — à confirmer, l'alternative
étant d'exiger des fonctions nommées, ce qui coûte des lignes.

Distinction définition/appel/affectation : `f(x)=…` n'est une définition que
si le membre gauche est un nom suivi de paramètres et que `f` n'est pas déjà
une variable ordinaire dans la portée — sinon erreur explicite plutôt que
réinterprétation silencieuse. Égalité : `==`, jamais `=`.

### 4.6 Collections

- Liste : `[1,2,3]`, indexation **base 0** (cohérent Rust/Python/IA ; le
  choix APL base 1 serait un faux ami massif), indices négatifs depuis la
  fin, `a[1..3]` tranche par plage inclusive, masque booléen `a[a>2]`.
- Dictionnaire : puisque `:` est réservé, proposition `#{a=1,b=2}` ou
  `d=[a=1,b=2]` (liste nommée). À trancher au corpus ; accès `d.a` et
  `d["a"]`, clé absente = erreur, `d.get(k,defaut)` pour le cas tolérant.
  Ordre d'insertion garanti.
- Chaînes : `"…"` avec interpolation `"x={x}"`, concaténation par `+`
  uniquement entre chaînes (pas de coercion nombre→chaîne), longueur en
  points de code Unicode, pas d'indexation de chaîne en v1 (tranches par
  fonctions de bibliothèque) pour éviter les pièges UTF-8.
- Pas de `null` : absence représentée par erreur ou valeur par défaut
  explicite ; `none` seulement si un besoin réel apparaît en phase 2.

### 4.7 Contrôle

- Condition : `if cond { … } else { … }`, condition **booléenne stricte**
  (pas de truthiness : `if 1` est une erreur de type).
- Expression conditionnelle : à trancher entre `cond?a:b` (familier mais
  réintroduit `:`) et forme `if` expression. Proposition : pas de ternaire
  en v1, `if` comme expression renvoyant une valeur.
- Boucles : `i:collection { … }` ou instruction unique sans accolades ;
  `while cond { … }` ; `break`/`continue` en mots-clés.
- Blocs par accolades, pas d'indentation significative : plus robuste au
  copier-coller et à la génération IA, coût en caractères compensé par la
  forme instruction unique sans accolades.
- Instructions séparées par saut de ligne ; `;` autorisé ; règles de
  continuation de ligne explicites (après opérateur, virgule, parenthèse
  ouverte).
- Commentaires `#`, shebang `#!/usr/bin/env zyn` accepté.

### 4.8 Nombres

- `i64` et `f64` uniquement en v1. Dépassement entier : **erreur**
  vérifiée, jamais de bouclage silencieux (cohérent « strict et
  déterministe ») ; grands entiers en bibliothèque ultérieure si besoin.
- `/` produit toujours un flottant (`4/2` → `2.0`, affiché `2.0`) ;
  `//` division entière plancher, `%` modulo de même convention
  (signe du diviseur), documentés avec exemples négatifs.
- Mélange entier/flottant : promotion définie vers `f64` en arithmétique ;
  comparaison exacte sans perte quand c'est possible ; `1==1.0` vrai.
- Booléens distincts des entiers : `true+1` est une erreur.
- Littéraux : `1_000`, `0xFF`, `1.5e3` ; pas de littéral flottant commençant
  par `.` (conflit avec `..`).

---

## 5. Typage : proposition

**Dynamique strict en v1, préparé pour un vérificateur statique optionnel.**

- Les types sont des propriétés des valeurs ; aucune coercion implicite hors
  promotion numérique définie ; conditions booléennes ; arité vérifiée.
- L'analyse sémantique résout les portées et les emplacements de variables,
  détecte les noms inconnus et les erreurs d'arité avant exécution quand
  c'est possible, sans prétendre inférer tous les types.
- Les annotations et l'inférence statique (`zyn check` approfondi) sont une
  évolution possible une fois le langage stabilisé ; l'AST et les diagnostics
  sont conçus pour les accueillir. Promettre l'inférence complète dès la
  phase 1, avec REPL, collections hétérogènes et E/S, serait la première
  promesse intenable du projet.

Si Rom entendait par « typage automatique » une inférence statique dès le
départ, c'est un arbitrage à expliciter avant la spécification : il change
le périmètre de la phase 1 du simple au double.

---

## 6. Identité syntaxique proposée (v0.1, non figée)

Principes :

1. **Une forme canonique par idée**, appliquée par `zyn fmt`.
2. **Expressions d'abord**, instructions minimales.
3. **Les opérateurs se vectorisent, `|` mappe, `op/` réduit, `:` parcourt,
   `>` en tête émet.**
4. **Aucune magie silencieuse** : pas de truthiness, pas de coercion, pas de
   recyclage de listes, pas de dépassement silencieux.
5. **ASCII d'abord** ; alias Unicode éventuels normalisés par le formateur,
   jamais une seconde grammaire.
6. **Lisible à voix haute** : si on ne peut pas le prononcer, c'est du golf.
7. **Chaque raccourci paie son loyer** : bruit supprimé ou information
   d'optimisation donnée au moteur.

Exemple de référence proposé :

```zyn
# Somme des carrés des nombres pairs jusqu'à 100
sq(x)=x^2
a=2,4..100
>+/(a|sq)

# Filtrage et masque
n=[3,1,4,1,5,9,2,6]
>n[n>3]
>sum(n|?x->x%2==0)

# Fonction multi-instructions
classify(x)={
  if x>0 { "positive" } else { "non-positive" }
}
>classify(-2)

# Boucle explicite quand l'effet de bord compte
i:1..5 >i*i
```

Innovation d'outillage associée : **`zyn expand`** affiche la forme dépliée
et explicite d'un programme dense (map/filtre/réduction dépliés en boucles,
plages matérialisées en description), pour l'audit humain et IA. La densité
est dans la surface, jamais dans la sémantique cachée. C'est le pendant ZYN
de la traçabilité SPYK, sans coupler les deux projets.

---

## 7. Rendre la concision performante : primitives du moteur

Le cœur de l'architecture : les constructions courtes correspondent à des
**noyaux primitifs** exécutés par le runtime Rust, pas à du sucre déplié en
boucles interprétées.

- **Plages paresseuses** : `2,4..100` est un objet (début, pas, fin), jamais
  une liste, tant qu'une opération ne force pas la matérialisation.
- **Vecteurs typés invisibles** : une liste homogène d'entiers/flottants/
  booléens est stockée en tableau contigu typé ; une liste hétérogène
  retombe sur un tableau de valeurs génériques. L'utilisateur ne voit qu'un
  seul type « liste » ; le moteur voit des noyaux spécialisés, sans boxing
  par élément. C'est la décision de performance la plus importante de la
  phase 1.
- **Fusion de pipelines** : `+/(a|f|?p)` s'exécute en une passe sans listes
  intermédiaires quand les fonctions sont pures ou quand l'ordre des effets
  de bord est préservé ; l'analyse sémantique marque la pureté quand elle
  peut la prouver, sinon exécution fidèle étape par étape.
- **Réutilisation mémoire** : valeurs partagées par comptage de références
  avec copie-sur-écriture ; une transformation sur un vecteur à référence
  unique réutilise son tampon.
- **Résolution statique des variables** : l'analyse attribue un emplacement
  à chaque variable ; l'interpréteur n'a aucun hachage de noms à l'exécution.
- **Pliage de constantes** et spécialisation des petits exposants entiers
  (`x^2` → `x*x`) dans l'analyse, avec sémantique de dépassement préservée.
- **Bibliothèque primitive** : tri stable, recherche, comptage,
  regroupement, min/max, somme/produit avec accumulateur élargi quand la
  sémantique le permet, E/S tamponnées, construction de chaînes efficace.
  Chaque fonction de bibliothèque fréquente est un noyau Rust, pas du ZYN
  interprété — jusqu'à un éventuel auto-hébergement partiel, plus tard.
- **Diagnostics structurés** : code d'erreur stable, position précise,
  attendu/trouvé, suggestion ; sortie `--json` pour les IA. Un message
  d'erreur court et réparable économise plus de tokens qu'un symbole.
- **Limites de ressources** : profondeur de récursion bornée avec erreur
  propre (jamais de crash), limites optionnelles d'allocation/temps pour
  l'embarquement.

Ce qui n'est **pas** promis : battre un compilateur sur du scalaire, SIMD et
parallélisme avant mesures (phase 3), JIT, compatibilité avec un écosystème
existant.

---

## 8. Architecture technique proposée

```text
source .zyn
  -> lexer (jetons + positions, ASCII d'abord, alias Unicode normalisés)
  -> parser déterministe (Pratt pour les expressions, descente récursive
     pour les instructions) -> AST avec positions
  -> analyse sémantique (portées, emplacements, arité, pureté prouvable,
     pliage de constantes, diagnostics)
  -> interpréteur (AST résolu ; noyaux vectoriels primitifs ; fusion)
  -> [phase 3] abaissement vers bytecode + VM à registres, même sémantique
```

- Workspace Rust : `zyn-core` (lexer/parser/AST/analyse/interpréteur,
  bibliothèque embarquable) et `zyn-cli` (binaire `zyn`, REPL, `fmt`,
  `check`, `expand`). Noms de crates à ajuster selon la décision de nom
  (§2) : la crate `zyn` est prise.
- Zéro dépendance externe en phase 1 ; toute dépendance ultérieure justifiée
  par écrit (besoin, alternatives std, coût taille/maintenance).
- Valeurs : énumération compacte ; entiers/flottants/booléens en ligne ;
  chaînes, listes typées, listes génériques, dictionnaires ordonnés,
  plages, fonctions (fermetures) par référence comptée copie-sur-écriture.
  Pas de ramasse-miettes traçant en v1 : les cycles de références sont soit
  impossibles par construction, soit documentés comme limitation.
- CLI : `zyn fichier.zyn [args]`, `zyn` seul = REPL (expressions affichées,
  multi-ligne détectée), `zyn -e 'code'`, `zyn fmt`, `zyn check`,
  `zyn expand`, codes de sortie stables (0 succès, 1 erreur d'exécution,
  2 erreur d'usage/analyse), diagnostics `--json`.
- Tests dès le premier code : tests unitaires lexer/parser/analyse,
  corpus doré programmes→sorties attendues, tests de propriétés sur les
  opérations vectorielles, fuzzing du lexer/parser (ne jamais paniquer sur
  une entrée quelconque), tests d'erreurs avec positions.

---

## 9. Feuille de route détaillée proposée

### Phase 0 — Conception (en cours, portes Go/No-Go de Rom)

- **0A. Décisions fondatrices** : nom (§2), modèle de typage (§5), indexation
  base 0, plages inclusives et notation de suite, dictionnaire, fonction
  anonyme, langue normative de la spécification. Chaque décision consignée
  avec alternatives écartées.
- **0B. Corpus de référence** : 30 à 50 petits programmes représentatifs
  (calcul, données, texte, fichiers, processus) écrits en ZYN proposé et en
  Python/Lua/AWK de référence ; mesure caractères et tokens (plusieurs
  tokenizers) ; c'est l'instrument qui tranche les notations, pas le goût.
- **0C. Spécification** : charte, grammaire EBNF complète, table de priorité
  et associativité, sémantique par construction, types et conversions,
  portées, erreurs (codes et messages), bibliothèque standard minimale
  listée fonction par fonction.
- **0D. Architecture** : document d'architecture interne (valeurs, noyaux,
  fusion, diagnostics), plan de tests, critères de sortie de phase 1.
- Porte de sortie phase 0 : spécification relue par Rom, corpus validé,
  message à SubQ préparé et validé. Aucun code produit avant cette porte,
  hors prototypes jetables explicitement étiquetés comme tels.

### Phase 1 — Premier interpréteur fonctionnel

- Lexer, parser, AST, analyse, interpréteur ; variables, arithmétique et
  logique strictes, conditions, boucles, fonctions, plages, listes et
  opérations vectorielles de base, map/filtre/réduction.
- Exécution `.zyn`, `-e`, REPL simple ; diagnostics avec positions.
- Tests automatisés complets sur le corpus ; compilation croisée
  x86_64/ARM64/ARMv7 en CI ; démarrage et taille de binaire mesurés et
  rapportés (mesures, pas promesses).
- Porte de sortie : corpus doré vert sur les trois architectures cibles en
  compilation, exécution réelle au moins x86_64 et ARM64 (S24+/Termux).

### Phase 2 — Langage exploitable

- Chaînes complètes, dictionnaires, modules et imports, E/S fichiers,
  processus système (sans shell par défaut : arguments en liste), arguments
  de script, bibliothèque standard minimale, `fmt`/`check`/`expand`
  stabilisés, erreurs rattrapables si le corpus les réclame.
- Porte de sortie : programmes réels non triviaux écrits en ZYN (dont au
  moins un usage dans l'écosystème Ruraam, sans couplage obligatoire).

### Phase 3 — Performances (après le langage, règle de Rom)

- Profilage, benchmarks reproductibles et publiés avec protocole, machines
  de référence i7-860 et S24+ ; évaluation bytecode/VM à registres ;
  optimisation mémoire ; SIMD et parallélisme déterministe seulement là où
  les mesures les justifient ; performances par watt en proxy mesuré,
  jamais en watts inventés.

---

## 10. Questions ouvertes pour Rom (arbitrages de phase 0)

1. **Nom** : conserver ZYN malgré les collisions (§2), ou renommer
   maintenant ?
2. **Typage** : dynamique strict v1 + vérificateur optionnel plus tard
   (proposition), ou inférence statique dès la phase 1 ?
3. **Notation de suite** `2,4..100` à la place de `2..100:2`, et `:`
   réservé à l'itération : accepté comme direction de corpus ?
4. **Dictionnaire** : `#{a=1}` ou `[a=1]` ou autre ?
5. **Fonction anonyme** `x->x^2` : oui, non, ou autre forme ?
6. **Langue normative** de la spécification : anglais (proposition) ou
   français ?
7. **Périmètre phase 1** : les opérations vectorielles et la fusion dès la
   phase 1 (proposition, c'est l'identité du langage) ou cœur scalaire
   d'abord et vecteurs en phase 2 ?

Aucune de ces questions ne bloque la rédaction du corpus 0B, qui servira
justement à trancher 3–5 par la mesure plutôt que par l'opinion.
