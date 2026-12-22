# Spécification du langage ZYQ — Phase 0C (brouillon normatif)

Statut : brouillon normatif validé comme base de conception par Rom le
2026-12-23. Le texte anglais fait foi ; cette traduction est synchronisée.
Rien n'est encore implémenté. « v1 » = périmètre du premier interpréteur.

## 1. Charte

ZYQ (« Zik », `.zyq`, commande `zyq`) — *Write less. Run fast.* Langage
généraliste, interprété, ultra-concis, implémenté depuis zéro en Rust stable,
indépendant de SPYK. Priorités : programmation et calcul, traitement
vectoriel et de données, scripting et automatisation système ; le moteur
embarquable est une quatrième exploitation indépendante. Règle de conception :
**compression sémantique** — chaque construction courte supprime du bruit
syntaxique ou expose une opération entière au moteur, sinon elle est rejetée.
Aucun LLVM, JIT ou compilation par l'utilisateur obligatoires. Léger,
portable, rootless. Construire d'abord, benchmarks ensuite ; aucune promesse
de performances sans mesures.

## 2. Structure lexicale

- Source UTF-8, syntaxe de base ASCII. Identifiants
  `[A-Za-z_][A-Za-z0-9_]*`, sauf `_`, `_1`, `_2`, … réservés (placeholders)
  et mots-clés : `if else while for in return break continue const true
  false none and or not`.
- Commentaires `#` jusqu'en fin de ligne. Ligne shebang ignorée.
- Entiers décimaux, séparateurs `_` admis. Flottants `1.5`, `1e9`, `1.5e-3`.
  Chaînes entre guillemets doubles, échappements `\" \\ \n \t \r \{`,
  interpolation `"{expr}"`. Pas de chaînes à apostrophes en v1.
- Séparateurs d'instructions : saut de ligne ou `;`. Blocs `{ ... }`, valeur
  = dernière expression ou `none`.
- Opérateurs (plus long d'abord) : `..` `->` `??` `==` `!=` `<=` `>=` `//`
  `|?` et `+ - * / % ^ < > = ! | ? : , . ( ) [ ] { }`.

## 3. Grammaire (EBNF, abrégée normative)

Voir la grammaire EBNF du texte anglais, identique. Résolutions d'ambiguïtés
normatives :

- `f/a` est **toujours une division**. La réduction préfixe n'existe que pour
  les opérateurs (`+/`, `*/`) ; la réduction générique s'écrit `fold(f, a)`.
  La grammaire ne dépend jamais des types à l'exécution.
- `{}` est un dictionnaire vide en position d'expression, un bloc vide en
  position d'instruction ; `{"a":1}` dictionnaire, `{ instruction }` bloc.
- `:` sert à l'itération après un identifiant en début d'instruction et de
  séparateur dans les dictionnaires. Aucun autre usage en v1.
- `a<b<c` est une erreur de syntaxe avec suggestion.
- L'opérande d'une réduction se lie au niveau puissance :
  `+/(2..100..2)^2` somme les carrés, `(+/a)^2` élève la somme au carré,
  `+/a+1` vaut `(+/a)+1`.

### Portée du placeholder

Une expression parenthésée contenant des placeholders non imbriqués dans une
fonction placeholder interne, une lambda ou un bloc **est** une fonction :
tous les `_` sont le même argument, `_1`/`_2` des arguments distincts. Cela
inclut les parenthèses d'appel : dans `stdin|?contains(_,"ERROR")`, l'appel
entier est le prédicat ; dans `split(_," ")[2]`, l'indexation s'applique au
résultat, à l'intérieur de la fonction. Les parenthèses de regroupement sans
placeholder ne créent jamais de fonction. Les groupes imbriqués sont des
fonctions séparées. Mélange `_`/`_1`, `_0`, trous et placeholder hors
parenthèses sont des erreurs avec suggestion. `expand` réécrit `(_*_)` en
`x->x*x`.

## 4. Opérateurs : priorités et associativités

Du plus fort au plus faible : appel/indexation/tranche · `^` (droite) ·
unaire `- ! not`, réductions `+/ */` · `* / // %` · `+ -` · pipe `| |?`
(gauche) · plage `..` · comparaisons (non associatives) · `and` · `or` ·
`??` (droite). `a|(_*2)+1` vaut `(a|(_*2))+1` ; `1..10|f` mappe sur la
plage. `-2^2 = -4`, `(-2)^2 = 4`, `2^-2 = 0.25`.

Vectorisation : arithmétique et comparaisons élément par élément sur listes
et plages, diffusion du scalaire ; liste-liste exige des longueurs égales
(erreur sinon, aucun recyclage). `a|f` mappe, `a|?p` filtre (prédicat
booléen obligatoire), `f(a)` passe la collection entière.

## 5. Types et conversions

Dynamique strict. Types : `none`, `bool`, `int` (i64), `float` (f64),
`str`, `list`, `dict` (ordre d'insertion), `range` (paresseux), `stream`
(paresseux à consommation unique), `func`. Aucune coercition implicite :
`"1"+1`, `1==true`, condition non booléenne sont des erreurs de type.
Mélange int/float promu en float ; comparaisons i64/f64 exactes, sans perte
par conversion. Conversions explicites : `int(x)`, `float(x)`, `str(x)`,
`num(s)`. Égalité structurelle pour listes et dictionnaires, identité pour
les fonctions.

## 6. Variables, mutabilité, fermetures, mémoire

- `x = expr` déclare `x` dans la portée courante s'il n'existe dans aucune
  portée englobante de la fonction, sinon affecte la liaison la plus proche.
  Les noms nouveaux d'un bloc meurent avec lui. Masquer un nom externe exige
  `local x = expr`, explicite.
- `const x = expr` : liaison non réaffectable ; le contenu d'une collection
  reste mutable (pas de gel profond en v1).
- Collections par référence : affectation et passage d'argument partagent,
  mutation visible par tous les alias. `copy(a)` copie superficielle.
- Fermetures : capture par référence des variables réaffectées (cellules
  partagées), comportement spécifié par le compteur 1, 2, 3. Récursion
  nommée par référence faible : aucun cycle par la seule récursion.
- Mémoire : comptage `Rc`, instances indépendantes confinées à un thread en
  v1. Cycles généraux : limitation connue, récupérés à la destruction de
  l'instance, comptabilisés dans la limite mémoire de l'instance — erreur de
  limite contrôlée, jamais d'OOM silencieux de l'hôte. Collecteur de cycles :
  extension future. Les hôtes longue durée recyclent les instances ou fixent
  des limites.

## 7. Numérique

- Dépassement entier = erreur, jamais de bouclage. `/` donne toujours un
  float ; `//` division plancher, `%` signe du diviseur ; division/modulo par
  zéro = erreur, entier comme flottant.
- `^` : int^int non négatif = int vérifié, exposant négatif = float,
  `0^0 = 1`, `0^-1` erreur.
- NaN/infinis seulement par opérations flottantes qui les produisent ;
  NaN != NaN, comparaisons d'ordre avec NaN fausses ; `is_nan`, `is_inf`.
  Formatage déterministe aller-retour le plus court, identique entre
  architectures pour la référence.
- Réductions : `+/` vide = `0`, `*/` vide = `1`, `fold(f,a)` vide = erreur,
  `fold(f,a,init)` utilise init. Ordre strictement gauche→droite ; les
  optimisations préservent résultat et première erreur, sans réassociation
  flottante.
- Plages inclusives paresseuses, bornes/pas entiers évalués une fois, pas nul
  = erreur, direction incohérente = vide, itération sûre aux bornes i64,
  `len` en arithmétique élargie avec erreur si > i64. `len`, indexation,
  `first`, `last`, appartenance, inversion en O(1) temps et mémoire.

## 8. Collections et flux

Listes hétérogènes base 0, index négatif depuis la fin, tranches par plages.
Dictionnaires en ordre d'insertion quelle que soit la graine de hachage.
Flux à consommation unique, relecture = erreur. Points de matérialisation
déclarés avec complexités ; `expand` affiche le plan. Mémoire des flux O(1)
en nombre d'éléments et O(plus long élément) — lignes : O(plus longue
ligne), pas O(fichier). Arrêt anticipé : `first`, `any`, `all`, `take`.

## 9. Erreurs et `??`

Catégories : **syntaxe** (jamais récupérable), **programmation** (type,
arité, nom indéfini, dépassement, division par zéro, capacité refusée —
jamais récupérable par `??`), **opérationnelle** (E/S, conversion, clé/index
absent, variable d'environnement absente — récupérable), **absence**
(`none`). `a ?? b` : si `a` est `none` ou lève une erreur opérationnelle,
évalue `b` paresseusement ; sinon rend `a` sans évaluer `b`. Le diagnostic
supprimé est conservé, accessible par `last_error()`. Le refus de capacité
n'est délibérément **pas** récupérable : le refus de l'hôte ne se masque pas
en silence. Pas de try/catch général en v1.

## 10. Bibliothèque standard minimale v1

Pures : `len count first last take drop sort reverse unique min max sum
product fold map filter any all group_by keys values items get copy type
str int float num upper lower split join trim contains starts_with ends_with
replace is_nan is_inf abs floor ceil round sqrt`.
Flux/fichiers (capacités) : `stdin` (flux de lignes), `lines(path)`,
`read(path)`, `write(path, text)`, `list_dir(path)`, `env(name[, default])`,
`args()`, `run(argv)` rendant `{"code":int,"out":str,"err":str}` sans shell,
`exit(code)`. `split` est un découpage simple, **pas** du CSV ; champs quotés
= extension future. Formes courtes adoptées : `stdin`, `lines(path)`.
Rejetés : alias `has`, `match(stdin,"ERROR")` spécialisé et ambigu,
variable de ligne implicite type AWK.

## 11. CLI, REPL, mode calculatrice

- `zyq fichier.zyq [args...]` : exécution sans affichage implicite.
- `zyq -e 'expr'` : si le programme se termine par une expression de valeur
  non `none`, l'affiche une fois. `zyq -e '2+3*4'` → `14` ;
  `zyq -e '+/(2..100..2)^2'` → `171700`. L'émission explicite `>` supprime
  l'affichage implicite : jamais de double. Les affectations n'affichent rien.
- `zyq` interactif : REPL, affiche chaque valeur d'expression, dernier
  résultat sous `ans` (`_` est réservé).
- `zyq -` : programme lu sur stdin ; le flux `stdin` est alors indisponible,
  le lire est une erreur opérationnelle.
- `zyq expand` : forme dépliée et plan. `zyq check` : analyse statique
  (syntaxe, portées, capacités déclarées et potentiellement nécessaires) ;
  les capacités réellement utilisées exigent l'observation à l'exécution
  (`--report-capabilities`).
- Diagnostics sur stderr, résultats sur stdout. Codes de sortie : 0 succès,
  1 erreur d'exécution, 2 usage/syntaxe. Pipe fermé sur stdout : sortie
  propre et silencieuse, code 0 documenté, jamais de panic. SIGINT : 130.

## 12. Capacités

Manifeste `# requires: fs.read, process` = **requises** ; l'hôte ou
l'utilisateur décide les **accordées** ; l'exécution observe les
**utilisées**. Exécution = requises ∩ accordées ; un script ne peut jamais
s'accorder de permissions, le manifeste est aussi une auto-restriction. Sans
manifeste : CLI accorde tout (le script tourne comme l'utilisateur),
embarqué n'accorde rien au-delà du calcul pur sauf décision de l'hôte.
Fonctions natives = code de confiance hors confinement ; fuel et échéances
gouvernent l'interpréteur, pas un appel natif en cours.

## 13. v1 contre extensions futures

v1 : tout ce qui précède. Futures, hors v1 : modules, CSV/JSON, flux
binaires, regex, collecteur de cycles, `freeze`, try/catch structuré,
vérificateur statique, VM bytecode, SIMD, réductions parallèles sous
préservation exacte, `compact`, opérateurs Unicode. Chacune devra justifier
un gain réel de concision, lisibilité, expressivité, fiabilité ou
optimisabilité.
