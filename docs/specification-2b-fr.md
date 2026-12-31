# ZYQ — Spécification phase 2B : JSON et extension de la bibliothèque standard

Statut : proposition normative, périmètre validé par Rom le 2026-12-23.
L'anglais fait foi ; cette traduction française est synchronisée.
Aucune implémentation avant audit conjoint et validation explicite de
Rom. Les 204 tests de la phase 1, la compatibilité ascendante et
l'indépendance des autres projets Ruraam sont préservés. Seule la
syntaxe ZYQ réelle est utilisée (`and`, jamais `&&`).

## Décisions et exclusions

Décisions : 24 nouvelles fonctions en cinq sous-lots (B1–B5) ; refus
explicites plutôt que conversions silencieuses ; `find_first` rend la
valeur ou `none` (ambiguïté documentée) ; `sign(NaN)` est `E_DOMAIN` ;
`min`/`max` gardent leurs signatures sur collection ; `bool` et
`range` reportées. Exclusions : CSV, HTTP, réseau, regex, modules,
dates, cryptographie (sauf le condensat SHA-256 non clé de B6), concurrence, nouvelle syntaxe, gestion avancée
des erreurs, VM, optimisations de performances. Pas d'alias
`to_upper`/`to_lower`.

Chaque primitive documente : signature, types acceptés et rendus,
comportement sur entrées vides, erreurs et positions, complexités
temporelle et mémoire, caractère paresseux ou matérialisant, capacités
requises, respect du fuel, des échéances et des limites mémoire,
compatibilité avec `expand`, `check` et les diagnostics JSON. Les
erreurs sont des diagnostics structurés avec positions ; les erreurs
opérationnelles sont récupérables par `??`, pas les erreurs de
programmation ni les refus de capacité.

## B1 — JSON natif

`from_json(str)`, `to_json(value)`, `to_json_pretty(value)`.
Rust stable, sans dépendance externe. Conformité RFC 8259.

- Correspondance : `null` JSON ↔ `none` ZYQ ; `true/false` ↔ bool ;
  chaînes ↔ str ; tableaux ↔ list ; objets ↔ dict, ordre d'insertion
  conservé.
- Nombres : les entiers représentables en i64 sont conservés
  exactement, même au-delà de 2^53 (limites d'interopérabilité
  JavaScript documentées) ; les entiers hors i64 sont une erreur
  explicite, jamais un arrondi silencieux ; les non-entiers deviennent
  float ; les résultats non finis sont refusés.
- `to_json` : clés de dictionnaire non textuelles refusées sans
  conversion ; cycles en erreur structurée ; NaN et infinis refusés,
  jamais remplacés par `null` ; limites de profondeur, mémoire, fuel
  et échéance respectées ; sortie compacte, clés en ordre d'insertion.
- `to_json_pretty` : indentation de deux espaces par défaut, mêmes refus.
- `from_json` : clés dupliquées refusées ; JSON invalide = erreur
  opérationnelle récupérable par `??`, avec position ; Unicode et
  échappements RFC 8259, paires de substitution incluses ; contenu
  après la valeur de premier niveau = erreur.
- Aller-retour : `from_json(to_json(v))` égale `v` pour toute valeur
  acceptée ; `to_json(from_json(s))` est la forme compacte canonique.
- Complexité O(n) temps et mémoire pour la valeur produite, sauf
  détection des clés dupliquées : avec la recherche linéaire actuelle
  elle peut devenir quadratique sur les gros objets. L'implémentation
  doit utiliser un index temporaire pendant l'analyse ou documenter
  la complexité réelle dans `expand` ; ce lot ne réécrit pas les
  dictionnaires. Aucune capacité requise.
- Codes d'erreur : JSON invalide, clés dupliquées et nombres hors
  limites sont des erreurs de données `E_JSON`, opérationnelles et
  récupérables par `??`, positionnées sur le décalage fautif. Les
  valeurs non sérialisables (cycles, NaN, infinis, clés non
  textuelles) sont des erreurs de programmation `E_JSON`, non
  récupérables. Les limites de ressources gardent leurs codes
  (`E_DEPTH`, `E_MEMORY`, `E_FUEL`, `E_DEADLINE`), jamais récupérables.
  Convention d'implémentation : un diagnostic `from_json` pointe son span
  sur l'appel `from_json(...)` et le message porte le décalage d'octet
  exact dans le JSON fautif. Les clés dupliquées sont détectées par un
  index temporaire pendant l'analyse (O(n) en moyenne) ; les
  dictionnaires eux-mêmes sont inchangés. Les valeurs sans forme JSON
  (range, seq, flux, fonction) sont refusées par `E_JSON`.

## B2 — Chaînes

Fonctions existantes conservées : `split join trim contains
starts_with ends_with replace upper lower len`.

- `trim_start(str)`, `trim_end(str)` : suppression des espaces
  initiaux/finaux, même définition que `trim`. O(n).
- `find(str, substring)` : première position, index base 0 en points
  de code Unicode, cohérent avec `len(str)` et l'indexation ; `none`
  si absent ; sous-chaîne vide rend 0. Pire cas O(n·m) documenté.
- `repeat(str, n)` : `n` entier ; `repeat(str,0)` rend `""` ; `n`
  négatif donne `E_RANGE` ; dimensions et budget mémoire vérifiés
  avant allocation ; dépassement en `E_OVERFLOW` ou `E_MEMORY`.

## B3 — Collections

Primitives existantes conservées, notamment `sort unique reverse
group_by take drop first last len count map filter fold keys values
items get copy`.

- `sort_by(coll, fn)` : tri stable ; fonction de clé évaluée
  exactement une fois par élément ; clés mutuellement comparables
  selon les règles de `sort`, sinon erreur de type structurée ;
  entrée non mutée ; matérialisant, O(n log n), O(n) mémoire.
- `flatten(coll)` : aplatit exclusivement les sous-listes immédiates,
  un seul niveau. Les éléments non-listes sont conservés sans
  transformation : aucun parcours récursif, aucune décomposition des
  chaînes, aucune consommation implicite des flux imbriqués. Entrées :
  list → liste matérialisée ; range/`seq` → `seq` paresseuse ; stream
  → stream paresseux à consommation unique ; autres types → `E_TYPE`.
  `flatten([1,[2,3],4])` rend `[1,2,3,4]`. Seul le conteneur
  extérieur est parcouru : un flux élément est conservé comme handle
  partagé, sans tirage, duplication, réinitialisation ni
  matérialisation — `flatten(stream)` transforme paresseusement le
  flux extérieur, `flatten([stream])` conserve le flux intérieur
  intact ; sa consommation exige une opération explicite comme
  `list(s)`. Ranges, `seq`, chaînes et dictionnaires imbriqués sont
  également conservés. Ordre, alias, erreurs différées et budgets
  préservés. Pas de `flatten_deep`, pas de récursion implicite, pas de
  fusion automatique de flux. `expand` annonce cette sémantique.
- `zip(a, b)` : couples `[x, y]` ; `E_LENGTH` dès qu'une différence
  de longueur est constatée — immédiate pour longueurs connues,
  différée pour les flux ; consommation éventuelle d'un élément
  supplémentaire documentée. Paresseux sur flux/séquences. Listes,
  plages, séquences et flux sont acceptés dans les deux positions : si au
  moins un opérande est un flux, le résultat est un flux paresseux à
  consommation unique ; sinon les règles ci-dessus s'appliquent. Aucune
  troncature silencieuse, aucune matérialisation implicite.
- `enumerate(coll)` : couples `[index, valeur]`, base 0 ; paresseux
  sur flux et séquences.
- `find_first(coll, predicate)` : première correspondance, arrêt
  immédiat ; `none` si aucune ; prédicat strictement booléen, sinon
  erreur de type structurée. **Ambiguïté documentée** : une valeur
  trouvée égale à `none` est indistinguable d'une absence ; exclure
  `none` dans le prédicat si la distinction compte.

Les primitives B3 facturent parcours, copies et snapshots de collections
au budget coopératif à granularité bornée (256 éléments) ; les tampons
temporaires sont libérés et non comptés ensuite. La comptabilisation
mémoire est approximative et aucune garantie anti-OOM absolue n'est
prétendue.

## B4 — Fichiers et chemins

- `append_file(path, text)` : ajout en fin de fichier, création si
  absent ; exige `fs.write` ; non atomique comme `write`, documenté.
- `exists(path)`, `is_file(path)`, `is_dir(path)` : exigent `fs.read` ;
  chemin absent rend `false` ; erreurs opérationnelles distinguées de
  l'absence et du refus de capacité (`E_CAPABILITY`, jamais
  récupérable).
- `basename(path)`, `dirname(path)`, `join_path(parts)` : purement
  lexicales, aucun accès au système de fichiers, aucune capacité.
  `join_path` accepte une liste de chaînes. Composants absolus,
  chemins vides, séparateurs et chemins relatifs spécifiés au corpus ;
  règles de la plateforme documentées par plateforme.
  Règles lexicales Unix (documentées) : `.` et `..` sont des composants
  ordinaires jamais résolus ; séparateurs répétés non normalisés.
  `basename("/a/b/")` = `b`, `basename("/")` = `/`, `basename("")` vide.
  `dirname("a")` = `.`, `dirname("/a")` = `/`, `dirname("")` = `.`,
  `dirname("a//b//")` = `a`. `join_path` joint par un `/`, un composant
  absolu réinitialise, un composant vide non initial laisse un séparateur
  final, `join_path([])` est vide. Seule une vraie liste de chaînes est
  acceptée : flux et autres itérables jamais consommés implicitement.
- Pas de suppression, renommage, permissions ni écriture récursive.

## B5 — Mathématiques

Fonctions existantes conservées : `abs floor ceil round sqrt sum
product is_nan is_inf`. Aucun changement silencieux de types de retour
ni de règles numériques. `min([a,b])` / `max([a,b])` conservés, pas de
surcharge binaire redondante.

- `clamp(value, min, max)` : `E_RANGE` si `min > max`, aucune
  inversion automatique ; NaN en argument donne `E_DOMAIN` ;
  comparaisons int/float exactes au-delà de 2^53.
- `sign(n)` : -1, 0 ou 1 ; `sign(-0.0)` et `sign(0.0)` rendent 0 ;
  les infinis rendent -1 et 1 ; `sign(NaN)` est `E_DOMAIN`.
- `mean(coll)` : résultat float ; `E_EMPTY` sur collection vide ;
  `E_TYPE` sur un élément non numérique ; consomme sa collection une seule
  fois (flux sans matérialiser), mémoire auxiliaire O(1). Chaque élément
  est converti en f64, accumulé séquentiellement de gauche à droite depuis
  `0.0`, puis divisé par le nombre d'éléments. IEEE 754 strict : aucune
  réassociation, aucune stabilisation, aucun résultat fini artificiel.

  | Entrée | Résultat |
  |---|---|
  | vide | `E_EMPTY` |
  | élément non numérique | `E_TYPE` |
  | un NaN | NaN (propagé) |
  | un seul signe d'infini | cet infini est conservé |
  | `+inf` et `-inf` | NaN |
  | entrées finies dont l'accumulation déborde | résultat IEEE (souvent infini), documenté, jamais une valeur finie stabilisée |
  | accumulation finie débordant en infini, puis infini de signe opposé | NaN (IEEE : `inf + (-inf)`) |
  | sinon | somme accumulée / nombre |

  `mean([1e16,1,-1e16])` vaut `0.0` (le `1` est perdu dans l'accumulation
  gauche→droite), jamais une valeur réassociée.
- `gcd(a, b)` : entiers uniquement ; résultat positif ou nul ;
  `gcd(0,0)=0` ; intermédiaires élargis ; `E_OVERFLOW` au-delà de i64.
- `lcm(a, b)` : entiers uniquement ; résultat positif ou nul ; zéro
  si un argument est nul ; intermédiaires élargis ; `E_OVERFLOW`.

## Règles transversales

- Fuel, échéance et limites mémoire s'appliquent dans chaque nouvelle
  primitive, parcours internes et matérialisations inclus, comme
  durci au lot 4-ter. Les natives de l'hôte restent du code de
  confiance hors préemption, documenté.
- `expand` annonce la complexité réelle et le caractère
  paresseux/matérialisant de chaque primitive ; `check` connaît les
  nouveaux noms, arités et capacités déclarées ; les diagnostics JSON
  portent les mêmes codes et positions que le texte.
- Portabilité : Linux ARM64 sous Termux/PRoot et Android ARM64 natif
  (Bionic) sont des qualifications distinctes. ARMv7 reste
  explicitement non qualifié jusqu'à mesure.


## B6 — SHA-256

`sha256(text)` accepte exactement une chaîne et renvoie le condensat
SHA-256 de ses octets UTF-8 sous forme de 64 caractères hexadécimaux
minuscules.

- Aucune normalisation Unicode ni autre transformation n'est effectuée.
- Le résultat est déterministe et identique sur toutes les cibles prises
  en charge.
- La fonction est pure : aucune E/S, aucune capacité requise, aucune
  modification de l'état du moteur ou de l'hôte.
- Algorithme : SHA-256, FIPS 180-4.
- Complexité : O(n) en temps et O(1) en mémoire auxiliaire, hors sortie
  de taille fixe.
- Les contrôles coopératifs de fuel et d'échéance interviennent pendant
  le traitement des blocs.
- Aucune dépendance externe.
- Cette primitive fournit un condensat non clé, pas une authentification,
  une signature numérique, un chiffrement ou une protection contre un
  acteur capable de réécrire le journal complet et de recalculer ses
  empreintes.

Vecteurs de test officiels : vecteurs NIST SHA-256 pour le message vide,
`abc`, le message de 448 bits, le message de 896 bits et un million
de caractères `a`.
