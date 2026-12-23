# ZYQ — Phase 0A finalisée : décisions et arbitrages

**Statut : orientations validées par Rom le 2026-12-23 comme base de travail.
Grammaire normative non encore figée (phase 0C). Aucun dépôt distant, aucune
publication, aucune réservation, rien transmis à SubQ.**

## Identité de travail

- Nom : **ZYQ**, prononciation **« Zik »**
- Extension : `.zyq` — Interpréteur : `zyq` — Slogan : *Write less. Run fast.*
- Dépôt envisagé : `Ruraam/ZYQ` (non créé)
- Repli : RYQ. Réserves connues : npm exact pris et inactif, entreprise
  ZYQ.ai active dans le logiciel, vérifications directes crates.io/PyPI/
  GitLab/Codeberg et marques restant à faire avant toute publication.

## Décisions validées

Typage dynamique strict v1 ; indexation base 0 ; plages inclusives et
paresseuses ; ASCII fondamental (Unicode facultatif) ; vectoriel dès la
phase 1 ; interpréteur de référence avant optimisations ; architecture Rust
embarquable core/CLI séparés ; `Rc` en première approche, instances
indépendantes ; exécution en flux ; spécification normative anglaise,
traduction française synchronisée ; `zyq expand` avec plan d'exécution ;
mode `--reference` et tests différentiels ; `zyq compact` piste ultérieure ;
manifeste de capacités optionnel ; corpus anti-hallucination. Trois domaines
prioritaires : programmation/calcul, vectoriel/données, scripting/
automatisation système ; moteur embarquable = quatrième exploitation
indépendante. Léger, portable, rootless, sans LLVM ni JIT obligatoires, sans
compilation préalable par l'utilisateur.

## 1. Placeholder : variante de Rom recommandée

Toutes les occurrences de `_` dans une même expression entre parenthèses
désignent **le même argument implicite** ; `_1`, `_2` désignent des arguments
distincts.

```zyn
a|(_*2)      a|(_*_)      a|(_^2+1)      a|?(_>2)
fold((_1+_2),a)   fold((_1-_2),a)   fold((_1/_2),a)
```

Règles proposées pour la spécification :

- `_` est réservé : ce n'est ni une variable ordinaire ni un « discard »
  d'affectation. `_=f()` est une erreur avec suggestion.
- Mélanger `_` et `_1` dans la même expression placeholder est une erreur.
- `_0` est interdit ; un trou (`_2` sans `_1`) est une erreur, pas une arité
  silencieuse avec argument ignoré.
- Imbrication : le placeholder appartient à l'expression parenthésée la plus
  interne ; `a|(_+sum(b|(_*2)))` doit être testé au corpus anti-hallucination
  car les IA risquent d'y lire un seul argument.
- Un placeholder hors parenthèses est une erreur (`a|_*2` refusé, suggestion
  `a|(_*2)`), pour garder une frontière visuelle nette.
- `zyq expand` déplie `(_*_)` en `x->x*x` et `(_1-_2)` en `(x,y)->x-y`.

Comparaison : la variante de Rom est plus expressive que ma proposition
initiale (plusieurs `_` = plusieurs arguments) au prix d'une règle à
apprendre ; elle gagne sur `(_*_)` et la symétrie. Mesure caractères :
`a|(_*_)` = 7, `a|x->x*x` = 8, section `a|(^2)` = 6. La section reste la plus
courte mais ambiguë hors commutativité ; le placeholder est recommandé.

## 2. Plages : `2..100..2` recommandé

| Forme | Appels/listes | Descendant | Négatifs | Lisibilité |
|---|---|---|---|---|
| `2,4..100` | collision virgule | `100,98..2` clair | `-10,-8..0` clair | mathématique |
| `2..100..2` | aucune | `100..2..-2` pas signé | `-10..0..2` clair | régulière |
| `2..100:2` | aucune | `100..2:-2` | `-10..0:2` | familier Python, mais `:` déjà itération et dictionnaire |

Recommandation : **`début..fin..pas`**, pas signé obligatoire en descendant
(`100..2..-2`), pas nul = erreur, direction incohérente = plage vide ou
erreur à trancher en 0C (proposition : vide, cohérent avec `1..0`),
bornes entières uniquement, expressions dynamiques `a..b..s` évaluées une
seule fois de gauche à droite, tranches `a[1..3..2]` même notation.
Priorité : la plage lie moins fort que l'arithmétique des bornes
(`1+1..10` = `2..10`), plus fort que le pipe ; `-2^2` et les bornes
extrêmes près de `i64::MIN/MAX` entrent au corpus d'erreurs.

## 3. Dictionnaires : `{"a":1,"b":2}`

La réutilisation de `:` en contexte grammatical distinct est acceptée :
itération `i:1..10`, dictionnaire `{"a":1}`. Clés dynamiques par expression
entre crochets dans le littéral à spécifier en 0C ; accès `d["a"]`, clé
absente = erreur, `d.get(k,defaut)` tolérant. Stockage : ordre d'insertion
garanti par la structure (vecteur d'entrées + index), **indépendamment de la
graine de hachage** — Rom a raison, une graine fixe n'est pas nécessaire au
déterminisme observable et la randomisation protège des collisions
provoquées. Seul l'ordre d'itération est observable, jamais l'ordre interne
de la table.

## 4. Mémoire et flux : complexités documentées

Les plages exploitent leur représentation arithmétique, sans parcours :

| Opération | Temps | Mémoire | Note |
|---|---|---|---|
| `len(1..1000000000)` | O(1) | O(1) | calcul élargi, erreur si > i64 |
| `(1..1000000000)[500]` | O(1) | O(1) | index négatif inclus |
| `first(range)`, `last(range)` | O(1) | O(1) | vide = erreur explicite |
| `x in range` | O(1) | O(1) | congruence modulo pas |
| inversion de plage | O(1) | O(1) | nouvelle plage |
| `count(flux)`, `+/(flux)` | O(n) | O(1) | parcours nécessaire |
| `sort`, `unique`, `group_by` | O(n log n)/O(n) | O(n)/O(k) | matérialisation déclarée |
| `take(k,flux)` | O(k) | O(1) | arrêt anticipé |

Chaque primitive de bibliothèque publie ses complexités temps/mémoire quand
elles sont déterminables, et `zyq expand` affiche le plan : source, étapes,
puits, matérialisations. `len` d'une plage extrême
(`i64::MIN..i64::MAX`) dépasse i64 : erreur explicite plutôt que valeur
fausse. La somme en forme close reste une optimisation ultérieure sous
preuve d'équivalence, erreurs comprises.

## 5. Capacités et sécurité

Trois ensembles distincts, toujours affichables (`zyq check` les rapporte) :

- **requises** : déclarées par le manifeste du script ;
- **accordées** : décidées par l'hôte ou l'utilisateur, jamais par le script ;
- **utilisées** : effectivement exercées pendant l'exécution.

Le manifeste ne peut jamais s'accorder de permissions : l'exécution reçoit
l'intersection requises ∩ accordées, et un refus est une erreur claire avant
ou pendant l'exécution selon la capacité. Limites honnêtes du confinement :
les fonctions natives fournies par l'hôte sont du code de confiance, hors
confinement — elles peuvent bloquer, allouer ou contourner les limites ;
fuel et échéances ne contrôlent que l'interpréteur, pas un appel natif en
cours ; aucune protection contre les canaux auxiliaires n'est promise.

## 6. Pipelines Unix : orientation validée, promesse bornée

Prévu dès la conception : lecture progressive de stdin (`lines()` en flux),
stdout pour les résultats, diagnostics exclusivement sur stderr, codes de
sortie documentés (0 succès, 1 erreur d'exécution, 2 erreur d'usage/analyse),
shebang `#!/usr/bin/env zyq`, `-e` pour les one-liners, traitement ligne par
ligne sans chargement intégral, flux binaires ultérieurs.

Deux points de vigilance :

- **Pipe fermé** : Rust ignore SIGPIPE par défaut ; écrire dans un pipe fermé
  (`zyq ... | head`) doit produire une sortie propre et silencieuse avec code
  documenté, pas un message d'erreur ni un panic. À spécifier et tester.
- **Concision réelle** : mesure du corpus 0B — `grep -c ERROR` (13 car.)
  bat `>count(lines()|?contains(_,"ERROR"))` (36), `wc -l` (5) bat
  `>count(lines())` (15), `sort -u` (7) bat l'équivalent ZYQ (22). ZYQ ne
  remplacera pas les outils spécialisés sur les tâches triviales ; sa valeur
  est la **composition en un seul processus** dès que la tâche combine
  filtre, transformation, calcul et formatage, là où grep/awk/sed/sort/wc
  s'enchaînent avec des formats intermédiaires fragiles. Aucune syntaxe
  implicite type AWK (`$_` automatique) en v1 : `lines()` explicite, le
  corpus dira si un raccourci mérite d'exister.

## 7. Problèmes de conception ouverts avant 0C

1. Fermetures et cycles de références (capture par référence + `Rc`) :
   stratégie à décider en spécification, fuite silencieuse inacceptable pour
   l'embarqué longue durée.
2. Gestion d'erreurs rattrapables : forme, périmètre, interaction avec les
   flux et l'arrêt anticipé — absente du corpus v1, à concevoir.
3. Constantes et mutabilité : pas encore de forme retenue.
4. Modules/imports et résolution de chemins, capacités associées.
5. Chaînes : indexation, tranches Unicode, interpolation imbriquée.
6. Processus : forme du résultat de `run(...)`, flux d'E/S des enfants,
   signaux.
7. Vérifications directes de disponibilité du nom ZYQ avant publication.
