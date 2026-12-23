# ZYQ — Corpus normatif (référence des futurs tests automatisés)

Statut : 2026-12-23. **Tous les résultats sont calculés à la main** ; aucun
interpréteur n'existe encore. Quand il existera, chaque entrée deviendra un
test automatisé et l'écart éventuel sera tranché contre la spécification,
pas contre l'implémentation. Format : programme → sortie ou code d'erreur.

## Programmes valides

| # | Programme | Sortie attendue |
|---|---|---|
| V01 | `>2+3*4` | `14` |
| V02 | `>+/(2..100..2)^2` | `171700` |
| V03 | `a=[3,1,4,1,5]; >+/(a\|?(_%2==0)\|(_^2))` | `16` |
| V04 | `>[1,2,3]==[1,2,4]` | `false` |
| V05 | `>eq([1,2,3],[1,2,4])` | `[true, true, false]` |
| V06 | `a=[1,5,2,8]; >a[a>3]` | `[5, 8]` |
| V07 | `counter()={ n=0; ()->{ n=n+1; n } }; c=counter(); >c(),c(),c()` | `1 2 3` |
| V08 | `>len(1..1000000000), (1..1000000000)[500]` | `1000000000 501` |
| V09 | `d={"a":1}; >get(d,"z",10)` | `10` |
| V10 | `>fold((_1-_2),[10,1,2])` | `7` |
| V11 | `>-2^2, 2^-2, 2^3^2, 0^0` | `-4 0.25 512 1` |
| V13 | `x=-9223372036854775808; >x/-1, x%-1` | `9223372036854775808.0 0` |
| V14 | `>count(stdin\|?contains(_,"ERROR"))` sur entrée `ERROR a\nok\nERROR b\n` | `2` |
| V15 | `port=num(env("PORT")) ?? 8080; >port` sans PORT | `8080` |
| V16 | `fib(n)=if n<2 {n} else {fib(n-1)+fib(n-2)}; >fib(15)` | `610` |
| V17 | `>sort(unique([5,2,5,1]))` | `[1, 2, 5]` |
| V18 | `a=[10,20]; b=1; >a\|(_*10)+b` | `[101, 201]` — parenthésage `(a\|(_*10))+b` |
| V19 | `>1..5\|(_*_)` | `[1, 4, 9, 16, 25]` |
| V20 | `fs=[]; i:1..3 append(fs,()->i); >fs[0](),fs[1](),fs[2]()` | `1 2 3` — capture par itération |

## Programmes invalides (code et position attendus)

| # | Programme | Erreur attendue |
|---|---|---|
| I01 | `if 1 { >"oui" }` | `E_TYPE` sur la condition |
| I02 | `>9223372036854775807+1` | `E_OVERFLOW` sur `+` |
| I03 | `a=[1]; >a\|_*2` | `E_PLACEHOLDER`, suggestion `a\|(_*2)` |
| I04 | `>(_+_1)` | `E_PLACEHOLDER` mélange |
| I05 | `>1..10..0` | `E_RANGE` pas nul |
| I06 | `>[1,2]+[1,2,3]` | `E_LENGTH` |
| I07 | `d={"a":1}; >d["z"]` | `E_KEY` opérationnelle, récupérable par `??` |
| I08 | `x=-9223372036854775808; >x//-1` | `E_OVERFLOW` |
| I09 | `>9223372036854775808` | `E_LITERAL` |
| I10 | `>1/0` | `E_DIVZERO` |
| I11 | `const x=1; x=2` | `E_CONST` |
| I12 | `>inconnu` | `E_UNDEFINED` |
| I13a | `a=[1,2]; s=0; i:a { s=s+i; a=[9] }; >s` | `3` — réaffectation sans effet sur l'itération en cours |
| I13b | `a=[1,2]; i:a { append(a,3) }` | `E_MUTATION` sur l'append pendant l'itération |
| I15 | `x=1 y=2` | `E_SYNTAX` sur `y`, séparateur obligatoire |
| I16 | `>1 2` | `E_SYNTAX` sur `2`, séparateur obligatoire |
| I14 | `>read("absent.txt")` sans capacité fs.read en embarqué | `E_CAPABILITY` (1:2), non récupérable par `??` |

## D1 capacités CLI (consolidation)

- `zyq -e '>read("f")'` → `E_CAPABILITY` (refus par défaut).
- `zyq --allow fs.read -e '>read("f")'` → contenu du fichier.
- `zyq --allow-all --deny env -e 'env("HOME")'` → `E_CAPABILITY` (`--deny`
  prioritaire).
- `zyq --allow env --deny env -e 'env("HOME")'` → `E_CAPABILITY`.
- `zyq --allow-all --manifest caps -e ...` → capacités = manifeste
  (restriction seulement).
- `zyq --manifest caps -e '>read("f")'` → `E_CAPABILITY` : un manifeste
  n'accorde jamais.
- `zyq --allow-all --manifest absent script.zyq` → `E_IO`, sans repli sur
  `script.zyq.manifest`.
- `zyq --allow-all -e '>args()' -- --allow env` → `["--allow", "env"]`.
- `zyq --allow-all --deny fs.read script.zyq` → le script se charge et
  s'exécute : charger le programme n'est pas la capacité `fs.read`.

## AST de référence (expressions sensibles)

Voir le tableau de parenthésage canonique de `specification-en.md` §3 :
`1..10|f`, `a|(_*2)+1`, `a+b|f`, `+/(2..100..2)^2`, `-2^2`, `2^3^2`,
`a??b??c`, `i:1..10 >i`, et les transformations placeholder du §4.

## Mémoire et flux (critères, pas encore mesurés)

- Cycle créé dans une instance, instance détruite : mémoire récupérée.
- `count(stdin|?contains(_,"ERROR"))` sur fichier volumineux : mémoire
  O(plus longue ligne), indépendante du nombre de lignes.
- `first(lines(path)|?contains(_,"FATAL"))` : lecture arrêtée à la première
  correspondance, fichier fermé.

La matrice par lot fait foi pour les critères d'acceptation :
voir `test-matrix.md`. V12 est supprimé et ne doit pas réapparaître.
