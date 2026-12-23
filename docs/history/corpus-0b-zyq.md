# ZYQ — Corpus de référence 0B

**Statut : corpus de conception du 2026-12-23, syntaxe proposée non figée.
Aucun programme n'a été exécuté : il n'existe pas encore d'interpréteur ZYQ.
Les sorties attendues sont calculées à la main. Les comptes de caractères
du §13 sont mesurés par script ; aucun coût en tokens n'est mesuré à ce
stade, faute d'outil tokenizer disponible dans cette passe — ce n'est pas
un blocage, la mesure viendra avec la spécification.**

Conventions utilisées dans le corpus : `>expr` émet, `|` mappe, `|?` filtre,
`+/` réduit, `_` placeholder (même argument), `_1/_2` arguments distincts,
`a..b..pas` plage inclusive paresseuse, `i:collection` itère,
`{"a":1}` dictionnaire, indexation base 0.

## 1. Calcul scalaire

```zyn
# C01 — arithmétique et priorité
>2+3*4^2
```
Attendu : `50`

```zyn
# C02 — division et modulo, signes
>7/2, 7//2, -7//2, -7%2
```
Attendu : `3.5 3 -4 1` (division plancher, modulo signe du diviseur)

```zyn
# C03 — fonction mathématique
f(x)=x^2+1
>f(3), f(-2)
```
Attendu : `10 5`

## 2. Calcul vectoriel

```zyn
# C04 — somme des carrés des pairs
>+/(2..100..2)^2
```
Attendu : `171700`

```zyn
# C05 — map, filtre, réduction composés
a=[3,1,4,1,5,9,2,6]
>+/(a|?(_%2==0)|(_^2))
```
Attendu : `56`

```zyn
# C06 — placeholder même argument
a=[1,2,3,4]
>a|(_*_)
```
Attendu : `[1, 4, 9, 16]`

```zyn
# C07 — masque booléen
n=[3,1,4,1,5,9,2,6]
>n[n>3]
```
Attendu : `[4, 5, 9, 6]`

```zyn
# C08 — opérations arithmétiques sur plages sans matérialisation
r=1..1000000000
>len(r), r[500], first(r), last(r)
```
Attendu : `1000000000 501 1 1000000000`, en O(1) mémoire et temps

## 3. Traitement de données

```zyn
# C09 — dictionnaire et accès tolérant
d={"a":1,"b":2}
>d["a"]+d.get("z",10)
```
Attendu : `11`

```zyn
# C10 — fréquence de mots
freq(words)={
  d={}
  w:words d[w]=d.get(w,0)+1
  d
}
>freq(["a","b","a"])
```
Attendu : `{"a": 2, "b": 1}` (ordre d'insertion garanti)

```zyn
# C11 — regroupement par parité
>group_by(1..6,(_%2))
```
Attendu : `{1: [1, 3, 5], 0: [2, 4, 6]}` — clés entières à confirmer en 0C

```zyn
# C12 — tri, unique, min/max
a=[5,2,5,1,2]
>sort(unique(a)), min(a), max(a)
```
Attendu : `[1, 2, 5] 1 5`

## 4. Chaînes

```zyn
# C13 — interpolation et casse
name="Rom"
>"Bonjour {name}, {len(name)} lettres", upper(name)
```
Attendu : `Bonjour Rom, 3 lettres ROM`

```zyn
# C14 — découpage et jonction
>join(split("a,b,c",",")|upper,"-")
```
Attendu : `A-B-C` — `upper` passé comme fonction au pipe

## 5. Fichiers et flux volumineux

```zyn
# C15 — comptage en flux, mémoire O(1)
>count(lines("app.log")|?contains(_,"ERROR"))
```

```zyn
# C16 — arrêt anticipé sur flux
>first(lines("app.log")|?contains(_,"FATAL"))
```
Ne lit que jusqu'à la première correspondance.

```zyn
# C17 — transformation fichier vers fichier, ligne par ligne
line:lines("in.txt") >upper(line)
```
Redirection shell vers le fichier de sortie ; mémoire O(1).

## 6. Pipelines Unix

```sh
# C18 — one-liner stdin
zyq -e '>count(stdin|?contains(_,"ERROR"))' < app.log
```

```sh
# C19 — composition remplaçant grep + awk + sort
zyq -e '>sort(stdin|?contains(_,"ERROR")|split(_," ")[2])' < app.log
```
Un seul processus, aucun format intermédiaire.

```zyn
#!/usr/bin/env zyq
# C20 — script exécutable par shebang, arguments
name=args()[0]
>"Bonjour {name}"
```

## 7. Automatisation système et processus

```zyn
# C21 — processus sans shell, arguments en liste
r=run(["ls","-la"])
>if r["code"]==0 { "ok" } else { "échec {r["code"]}" }
```
Forme du résultat de `run` à spécifier en 0C.

```zyn
# C22 — variable d'environnement avec défaut
>env("HOME"), env("ZYQ_MODE","prod")
```

## 8. Fonctions et algorithmes classiques

```zyn
# C23 — Fibonacci récursif
fib(n)=if n<2 {n} else {fib(n-1)+fib(n-2)}
>fib(15)
```
Attendu : `610`

```zyn
# C24 — PGCD
gcd(a,b)=if b==0 {a} else {gcd(b,a%b)}
>gcd(48,36)
```
Attendu : `12`

```zyn
# C25 — fermeture compteur (sémantique de capture à spécifier)
counter()={
  n=0
  ()->{ n=n+1; n }
}
c=counter()
>c(), c(), c()
```
Attendu si capture par référence : `1 2 3`. Ce programme est le test qui
force la décision sur les cycles de références.

```zyn
# C26 — réduction par fonction distincte
>fold((_1-_2),[10,1,2])
```
Attendu : `7` (pliage à gauche : (10-1)-2)

## 9. Programmes réalistes

```zyn
# C27 — analyseur de log : erreurs par service
counts={}
line:lines("app.log") {
  parts=split(line," ")
  if parts[1]=="ERROR" { counts[parts[2]]=counts.get(parts[2],0)+1 }
}
k:keys(counts) >"{k}: {counts[k]}"
```

```zyn
# C28 — rapport champs séparés par virgule (split simple, PAS du CSV quoté)
totals={}
row:lines("ventes.csv")|?(_!="") {
  f=split(row,",")
  totals[f[0]]=totals.get(f[0],0)+num(f[2])
}
>totals
```

```zyn
# C29 — renommage en masse, simulation d'abord (aucune écriture)
name:list_dir(".")|?ends_with(_,".tmp") >"mv {name} {replace(name,".tmp",".bak")}"
```

## 10. Cas d'erreur et ambiguïtés (diagnostics attendus)

```zyn
# E01 — condition non booléenne
if 1 { >"oui" }
```
Erreur de type localisée, pas de truthiness.

```zyn
# E02 — dépassement entier
>9223372036854775807+1
```
Erreur de dépassement, jamais de bouclage silencieux.

```zyn
# E03 — placeholder hors parenthèses
a|_*2
```
Erreur, suggestion `a|(_*2)`.

```zyn
# E04 — mélange _ et _1
(_+_1)
```
Erreur explicite.

```zyn
# E05 — pas nul
1..10..0
```
Erreur à l'évaluation de la plage.

```zyn
# E06 — longueurs incompatibles, pas de recyclage
[1,2]+[1,2,3]
```
Erreur de longueur.

```zyn
# E07 — clé absente
d={"a":1}
>d["z"]
```
Erreur, suggestion `d.get("z", defaut)`.

```zyn
# E08 — f/a est une division, toujours
f/a
```
La grammaire ne dépend pas des types : `f/a` divise. La réduction
s'écrit `fold(f,a)` ; la réduction préfixe n'existe que pour les
opérateurs (`+/a`, `*/a`).

## 11. Variantes en concurrence dans le corpus

- Placeholder : `(_*_)` (Rom, même argument) contre lambda `x->x*x` contre
  section `(^2)` — caractères mesurés au §13, génération IA à mesurer.
- Plages : `2..100..2` (recommandé) contre `2,4..100` contre `2..100:2`.
- Dictionnaire : `{"a":1}` retenu, `{a=1}` et `[a=1]` écartés.
- Réduction générique : `fold(f,a)` contre forme pipeline `a|/f` à tester.

## 12. Ce que le corpus ne couvre pas encore

Erreurs rattrapables, modules, constantes/mutabilité, flux binaires,
concurrence, dates, JSON, réseau. Volontairement hors v1 ou à concevoir
avant de les écrire en ZYQ — les inventer dans le corpus figerait des
décisions non prises.

## 13. Mesures de concision (caractères, mesurées par script)

| Tâche | ZYQ | Référence | Écart |
|---|---|---|---|
| Somme carrés pairs | 16 | Python 39 | −23 |
| Map double | 8 | Python 23 | −15 |
| Filtre | 9 | Python 28 | −19 |
| Filtre+map+somme | 22 | Python 36 | −14 |
| Boucle affichage | 13 | Python 32 | −19 |
| Fibonacci | 42 | Python 51 | −9 |
| Compter ERROR (stdin) | 36 | `grep -c` 13 | **+23** |
| Compter ERROR (stdin) | 36 | AWK 33 | +3 |
| Nombre de lignes | 15 | `wc -l` 5 | **+10** |
| Tri unique | 22 | `sort -u` 7 | **+15** |
| Somme champ CSV | 33 | AWK 30 | +3 |

Lecture honnête : ZYQ gagne nettement contre Python sur le vectoriel, perd
contre les outils Unix spécialisés sur les tâches triviales, et se place au
niveau d'AWK sur les one-liners de flux. Sa valeur en pipeline est la
composition en un processus, pas la victoire caractère par caractère.
Coûts en tokens et taux de génération IA correcte : **non mesurés** dans
cette passe, à mesurer avant de figer la grammaire si les outils le
permettent, sans en faire un blocage.


## 14. Corrections 0C (2026-12-23)

- E08 corrigé : `f/a` est une division, point ; aucune ambiguïté grammaticale.
- Portée de `_` précisée dans la spécification 0C §3 : l'expression
  parenthésée entière est la fonction, y compris `contains(_,"ERROR")` et
  `split(_," ")[2]` ; les parenthèses de regroupement sans `_` ne créent
  jamais de fonction.
- Mémoire des flux : O(1) en nombre de lignes, O(plus longue ligne).
- `zyq check` est statique ; capacités utilisées = observation à l'exécution.
- Sans manifeste : CLI accorde tout, embarqué n'accorde que le calcul pur.
- `split` par virgule n'est pas du CSV ; champs quotés = extension future.
- Priorité : `+/(2..100..2)^2` somme les carrés (réduction au niveau
  puissance) ; `(+/a)^2` élève la somme au carré.
- Cas malformés ajoutés en conception : ligne incomplète ou champ absent
  dans C27/C28 doivent produire une erreur opérationnelle localisée,
  récupérable par `??` avec valeur de secours, jamais un plantage ni une
  valeur silencieusement fausse ; conversion `num(f[2])` invalide idem.
