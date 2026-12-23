# ZYQ — Matrice de tests phase 2B et critères d'acceptation

Chaque cas : identifiant stable, sous-lot, programme, entrées/
environnement, stdout, stderr, code de sortie. Les 204 tests de la
phase 1 sont préservés intégralement, aucun supprimé, ignoré ni
affaibli. Cinq commandes Cargo (fmt, clippy strict, test debug, test
release, build release), zéro crate externe, aucun `unsafe`.

## Critères par sous-lot

- B1 : RFC 8259, Unicode/échappements/paires de substitution,
  aller-retour, i64 exact >2^53, hors i64 refusé, clés dupliquées
  refusées, cycles/NaN/infinis/clés non textuelles refusés, limites
  profondeur/mémoire/fuel/échéance, pretty 2 espaces.
- B2 : trim_start/end cohérents avec trim ; find en points de code ;
  repeat borné avant allocation, E_RANGE/E_OVERFLOW/E_MEMORY.
- B3 : sort_by stable, clé évaluée une fois (compteur d'effets de
  bord), entrée non mutée ; flatten un niveau, comportement par type
  d'entrée (list/range/seq/stream) explicite ; zip E_LENGTH immédiate
  et différée, consommation supplémentaire mesurée ; enumerate
  paresseux sur flux infini avec take ; find_first arrêt anticipé
  prouvé, prédicat strict, ambiguïté none testée.
- B4 : append_file création+ajout, non-atomique documenté ; exists/
  is_file/is_dir sous fs.read, absence vs erreur vs E_CAPABILITY
  distinguées, refus non récupérable ; lexicales sans capacité ni
  accès FS, cas absolus/vides/relatifs par plateforme.
- B5 : clamp E_RANGE ; sign -0.0/0.0/infinis/NaN E_DOMAIN ; mean
  E_EMPTY, flux sans matérialisation, O(1) auxiliaire ; gcd/lcm
  signes, zéros, intermédiaires élargis, E_OVERFLOW, entiers seuls.

## B1 JSON — scénarios exécutables précis (R03)

Chaque scénario est exécuté en CLI (`zyq -e`), avec vérification texte et,
pour les erreurs, JSON (même code, même position). `fb` = fallback.

| ID | Programme complet | Fixtures/capacités | stdout exact | stderr / position | Code | Propriétés |
|---|---|---|---|---|---|---|
| J01 | `>from_json("\{\"a\":1}")` | — | `{"a": 1}` | — | 0 | null/objets/ordre |
| J02 | `>from_json("9007199254740993")` | — | `9007199254740993` | — | 0 | i64 exact >2^53 |
| J03 | `from_json("\{\"a\":1,\"a\":2}")` | — | — | `E_JSON` offset 7, clé `a` dupliquée | 1 | clé dupliquée refusée |
| J04 | `>from_json("bad") ?? "fb"` | — | `fb` | `last_error()` = `E_JSON` | 0 | lecture récupérable |
| J05 | `x=1e308*10.0; n=x-x; to_json(n)` | — | — | `E_JSON` non récupérable | 1 | NaN refusé, jamais null |
| J06 | `d={}; d["self"]=d; to_json(d)` | — | — | `E_JSON` | 1 | cycle refusé |
| J07 | `to_json({1:"x"})` | — | — | `E_JSON` | 1 | clé non textuelle refusée |
| J08 | `v={"a":[1,2],"b":{"c":true},"z":none}; >from_json(to_json(v))==v, keys(from_json(to_json(v)))` | — | `true ["a", "b", "z"]` | — | 0 | aller-retour + ordre |
| J09 | `>to_json_pretty({"a":[1,true]})` | — | voir ci-dessous | — | 0 | pretty 2 espaces |

J09, stdout exact :

```
{
  "a": [
    1,
    true
  ]
}
```

Cas supplémentaires exigés par B1 (minimums) : chaîne Unicode et
échappements RFC 8259 (dont paire de substitution), contenu après la valeur
refusé, nombre hors i64 refusé, `from_json("1e999")` refusé, aller-retour
des flottants, objets vides, tableaux vides.

## B1 JSON — R01 (récupérabilité)

| ID | Programme | stdout | stderr | Code |
|---|---|---|---|---|
| R01-a | `>from_json("bad") ?? "fallback"` | `fallback` | diagnostic conservé dans `last_error()` | 0 |
| R01-b | `to_json({1:"x"}) ?? "fallback"` | — | `E_JSON` | 1 |
| R01-c | `x=0; f()={x=x+1; "fb"}; v=from_json("1") ?? f(); >x` | `0` | — | 0 |
| R01-d | limits basses (fuel/échéance/mémoire) sur `from_json`/`to_json` | — | `E_FUEL`/`E_DEADLINE`/`E_MEMORY`, jamais `E_JSON` | 1 |

## B2 Chaînes — scénarios exécutables précis (R03)

| ID | Programme complet | stdout exact | stderr | Code | Propriétés |
|---|---|---|---|---|---|
| S01a | `>trim_start("  ab ")` | `ab ` | — | 0 | espaces de tête seulement |
| S01b | `>trim_end("  ab ")` | `  ab` | — | 0 | espaces de fin seulement |
| S01c | `>len(trim_start("")), len(trim_end(""))` | `0 0` | — | 0 | chaîne vide |
| S01d | `s="  x  "; >trim_start(s)=="x  ", trim_end(s)=="  x", trim(s)=="x"` | `true true true` | — | 0 | identique à `trim` |
| S01e | `>len(trim_start("\t\n x")), len(trim_end("x \t\n"))` | `1 1` | — | 0 | tabulations/sauts |
| S01f | espaces Unicode littéraux U+00A0 et U+2003 : `>len(trim_start("…x")), len(trim_end("x…"))` | `1 1` | — | 0 | espaces Unicode |
| S02a | `>find("héllo","l")` | `2` | — | 0 | multi-octets, points de code |
| S02b | `>find("abc","z")` | `none` | — | 0 | absent |
| S02c | `>find("abc","")` | `0` | — | 0 | sous-chaîne vide |
| S02d | `>find("a😀b😀","😀")` | `1` | — | 0 | emoji, première occurrence |
| S02e | `>find("e<U+0301>x","x")` | `2` | — | 0 | accent combiné = 2 points de code |
| S02f | `>find("é","e")` | `none` | — | 0 | aucune normalisation |
| S02g | `>find("😀a","a")` | `1` | — | 0 | jamais un index d'octets |
| S03a | `>repeat("ab",3)` | `ababab` | — | 0 | répétition |
| S03b | `>len(repeat("ab",0))` | `0` | — | 0 | zéro |
| S03c | `>len(repeat("",9223372036854775807))` | `0` | — | 0 | vide immédiat |
| S03d | `repeat("ab",-1)` | — | `E_RANGE` | 1 | négatif |
| S03e | `repeat("ab","x")` | — | `E_TYPE` | 1 | type incorrect |
| S03f | limite mémoire 1 Kio (API) : `repeat("ab",1000000)` | — | `E_MEMORY` | 1 | budget avant allocation |
| S03g | `repeat("ab",9223372036854775807)` | — | `E_OVERFLOW` ou `E_MEMORY` selon la plateforme | 1 | dimension débordante |

## Transversal

- Fuel/échéance/mémoire dans chaque primitive, parcours internes
  inclus (modèle lot 4-ter) ; expand annonce complexités réelles ;
  check connaît noms/arités/capacités ; diagnostics JSON = texte.
- Qualification ARM64 et x86-64 sur le commit final ; Termux/PRoot
  et Bionic natif distingués ; ARMv7 explicitement non qualifié.
- Audits indépendants Muse et ChatGPT sur le commit final ; aucune
  fusion ni publication sans validation de Rom ; aucun code transmis
  à SubQ avant sa validation de la spécification.

## Cas détaillés (identifiants stables)

Format : id | programme | entrée/environnement | stdout | stderr | code.
Les diagnostics sont vérifiés en texte et en JSON (même code/position).

- J01 | `>from_json("\{\"a\":1}")` | — | `{"a": 1}` | — | 0
- J02 | `>from_json("9007199254740993")` | — | `9007199254740993` | — | 0
- J03 | `from_json("\{\"a\":1,\"a\":2}")` | — | — | E_JSON positionné | 1
- J04 | `>from_json("bad") ?? "fb"` | — | `fb` | — | 0
- J05 | `x=1e308*10.0; n=x-x; to_json(n)` | — | — | E_JSON non récupérable | 1
- J06 | cycle dict + `to_json` | — | — | E_JSON | 1
- J07 | `to_json({1:"x"})` | — | — | E_JSON | 1
- J08 | aller-retour imbriqué + ordre des clés | — | égalité | — | 0
- J09 | pretty 2 espaces | — | sortie exacte | — | 0
- S01 | trim_start/trim_end | — | corpus | — | 0
- S02 | find points de code, absent, vide | — | 2 / none / 0 | — | 0
- S03 | repeat 3/0/-1, budget mémoire | — | corpus / E_RANGE / E_MEMORY | — | 0/1
- C01 | sort_by stable, clé une fois (compteur), entrée intacte | — | corpus | — | 0
- C02 | flatten([1,[2,3],4]) | — | [1, 2, 3, 4] | — | 0
- C03 | flatten([s]) absence de tirage, identité handle, références
  multiples, flux épuisé, liste cyclique | flux instrumenté | intact | — | 0
- C04 | flatten sur range/seq/stream, take borné | flux infini | préfixe | — | 0
- C05 | zip égal, E_LENGTH immédiate et différée, consommation mesurée | — | corpus | E_LENGTH | 0/1
- C06 | enumerate flux infini + take | — | préfixe base 0 | — | 0
- C07 | find_first arrêt anticipé, absence, prédicat non booléen,
  ambiguïté none | compteur | corpus | erreur type | 0/1
- F01 | append_file création + ajout + relecture | tmp | contenu | — | 0
- F02 | exists/is_file/is_dir, absence vs erreur | tmp | booléens | — | 0
- F03 | sans fs.read : E_CAPABILITY, `??` ne récupère pas | manifeste | — | E_CAPABILITY | 1
- F04 | basename/dirname/join_path absolus, vides, relatifs | — | corpus | — | 0
- M01 | clamp bornes, min>max E_RANGE, NaN E_DOMAIN, exact >2^53 | — | corpus | codes | 0/1
- M02 | sign -1/0/1, -0.0, infinis, NaN construit E_DOMAIN | — | corpus | E_DOMAIN | 0/1
- M03 | mean float, E_EMPTY, flux sans matérialisation, NaN | — | 2.5 | E_EMPTY | 0/1
- M04 | gcd/lcm signes, zéros, E_OVERFLOW, non-entiers | — | corpus | codes | 0/1
- T01 | fuel/échéance/mémoire dans chaque primitive | limites basses | — | E_FUEL/E_DEADLINE/E_MEMORY | 1
- T02 | expand complexités réelles dont flatten et doublons JSON | — | plans exacts | — | 0
- T03 | check noms/arités/capacités des 24 fonctions | — | 0/2 selon cas | diagnostics | 0/2
