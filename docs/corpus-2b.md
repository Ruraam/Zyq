# ZYQ — Corpus phase 2B (valide et invalide)

Résultats calculés à la main avant implémentation. Syntaxe ZYQ réelle
uniquement (`and`, pas `&&`). En cas d'écart, trancher contre la
spécification 2B, pas contre l'implémentation.

## B1 JSON — valides

- `>from_json("\{\"a\":1,\"b\":[true,null]}")` → `{"a": 1, "b": [true, none]}`
- `>to_json({"a":1,"b":[true,none]})` → `{"a":1,"b":[true,null]}`
- `>from_json("9007199254740993")` → `9007199254740993` (exact, >2^53)
- `>from_json("\"héllo\\n\"")` → chaîne avec saut de ligne
- `>from_json("bad") ?? "fallback"` → `fallback`
- Aller-retour sur valeurs imbriquées, ordre des clés conservé.

## B1 JSON — invalides

- `to_json({1:"x"})` → erreur structurée (clé non textuelle)
- `d={}; d["self"]=d; to_json(d)` → erreur structurée (cycle)
- NaN construit réellement : `x=1e308*10.0; n=x-x; >is_nan(n)` →
  `true` ; puis `to_json(n)` → refus `E_JSON`, jamais `null` ;
  `sign(n)` → `E_DOMAIN`
- `from_json("\{\"a\":1,\"a\":2}")` → erreur (clé dupliquée)
- `from_json("99999999999999999999")` → erreur explicite (hors i64)
- `from_json("\{} garbage")` → erreur (contenu après la valeur)

## B2 Chaînes

- `>trim_start("  ab ")` → `ab ` ; `>trim_end("  ab ")` → `  ab`
- `>find("héllo","l")` → `2` ; `>find("abc","z")` → `none` ;
  `>find("abc","")` → `0`
- `>repeat("ab",3)` → `ababab` ; `>repeat("ab",0)` → `` ;
  `repeat("ab",-1)` → `E_RANGE`

## B3 Collections

- `>sort_by(["bbb","a","cc"],len)` → `["a", "cc", "bbb"]` (stable)
- `>flatten([1,[2,3],4])` → `[1, 2, 3, 4]` (scalaires conservés) ;
  `flatten([[1,[2]],3])` → `[1, [2], 3]` (un niveau) ; chaînes,
  ranges, seq, dictionnaires et flux imbriqués conservés intacts ;
  `flatten([s])` ne tire rien du flux `s` (test d'absence de tirage,
  identité du handle, références multiples, flux épuisé, liste
  cyclique) ; `flatten(42)` → `E_TYPE`
- `>zip([1,2],["a","b"])` → `[[1, "a"], [2, "b"]]` ; zip accepte
  listes, plages, séquences et flux dans les deux sens, un opérande
  flux rendant un flux paresseux à consommation unique
- `zip([1,2,3],["a"])` → `E_LENGTH` immédiat
- `>enumerate(["a","b"])` → `[[0, "a"], [1, "b"]]`
- `>find_first(1..100,(_%7==0))` → `7` ; absence → `none` ;
  prédicat non booléen → erreur type ; valeur `none` trouvée :
  ambiguïté documentée, test explicite.

## B4 Fichiers et chemins

- `append_file` crée puis ajoute ; contenu relu par `read`.
- `exists` vrai/faux ; `is_file`/`is_dir` distinguent ; sous manifeste
  sans `fs.read` → `E_CAPABILITY` non récupérable par `??`.
- `>basename("/a/b/c.txt")` → `c.txt` ; `>dirname("/a/b/c.txt")` →
  `/a/b` ; `>join_path(["a","b","c"])` → `a/b/c`
- `>basename("/a/b/")` → `b` ; `>basename("/")` → `/` ; `>basename("")`
  → chaîne vide
- `>dirname("a")` → `.` ; `>dirname("/a")` → `/` ; `>dirname("")` → `.` ;
  `>dirname("a//b//")` → `a`
- `>join_path(["a","/b","c"])` → `/b/c` ; `>join_path(["a",""])` → `a/` ;
  `>join_path([])` → chaîne vide ; `join_path(1..3)` → `E_TYPE` (aucun
  itérable implicite)

## B5 Mathématiques

- `>clamp(15,0,10)` → `10` ; `clamp(5,10,0)` → `E_RANGE` ;
  `>clamp(9007199254740993,9007199254740992.0,1e19)` → entier exact
  `9007199254740993` (pas de conversion flottante) ; NaN → `E_DOMAIN`
- `>sign(-3), sign(0.0), sign(-0.0)` → `-1 0 0` ; infinis → `-1`/`1` ;
  NaN → `E_DOMAIN`
- `>mean([1,2,3,4])` → `2.5` ; `mean([])` → `E_EMPTY` ;
  `>mean([1e16,1,-1e16])` → `0.0` (ordre séquentiel) ;
  `>mean([1e308,1e308])` → `inf` (débordement d'accumulation documenté) ;
  `>mean([1e308*10,-1e308*10])` → `nan` (infinis opposés) ;
  `>mean(stdin|num), count(stdin)` sur `1\n2\n3\n` → `2.0 0` (flux
  consommé une seule fois) ; `first` sur un flux épuisé → `E_EMPTY`,
  jamais `none`
- `>gcd(12,18), gcd(0,0), gcd(-12,18)` → `6 0 6` ;
  `>lcm(4,6), lcm(0,5), lcm(-4,6)` → `12 0 12` ;
  `gcd(-9223372036854775808,0)` → `E_OVERFLOW`


- `>clamp(15,0,10)` → `10` ; `clamp(5,10,0)` → `E_RANGE`
- `>sign(-3)` → `-1` ; `>sign(0.0)` → `0` ; NaN construit comme en B1,
  `sign(n)` → `E_DOMAIN`
- `>mean([1,2,3,4])` → `2.5` ; `mean([])` → `E_EMPTY`
- `>gcd(12,18)` → `6` ; `>gcd(0,0)` → `0` ; `>gcd(-12,18)` → `6`
- `>lcm(4,6)` → `12` ; `>lcm(0,5)` → `0` ; dépassement i64 →
  `E_OVERFLOW` ; arguments non entiers → erreur type.
