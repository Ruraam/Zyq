# ZYQ — Matrice de tests par lot

Chaque lot exige tous les tests de son périmètre et conserve ceux des lots
précédents. Un test futur est hors périmètre, jamais comptabilisé comme
réussi. Aucun contournement par simulation ou résultat codé en dur.
Résultats calculés à la main, à confronter à la spécification en cas d'écart.
V12 a été supprimé en consolidation et ne doit pas réapparaître.

| ID | Fonctionnalité | Lot | Programme | Entrées/env | stdout | stderr | Code |
|---|---|---|---|---|---|---|---|
| V01 | arithmétique | 1 | `>2+3*4` | — | `14` | — | 0 |
| V02 | plage, pipe, réduction, puissance | 1 | `>+/(2..100..2)^2` | — | `171700` | — | 0 |
| V03 | filtre, map, somme | 1 | `a=[3,1,4,1,5]; >+/(a\|?(_%2==0)\|(_^2))` | — | `16` | — | 0 |
| V04 | égalité structurelle | 1 | `>[1,2,3]==[1,2,4]` | — | `false` | — | 0 |
| V05 | eq élément par élément | 1 | `>eq([1,2,3],[1,2,4])` | — | `[true, true, false]` | — | 0 |
| V06 | masque | 1 | `a=[1,5,2,8]; >a[a>3]` | — | `[5, 8]` | — | 0 |
| V07 | fermeture compteur | 1 | `counter()={ n=0; ()->{ n=n+1; n } }; c=counter(); >c(),c(),c()` | — | `1 2 3` | — | 0 |
| V08 | plage O(1) | 1 | `>len(1..1000000000), (1..1000000000)[500]` | — | `1000000000 501` | — | 0 |
| V09 | dictionnaire, get | 3 | `d={"a":1}; >get(d,"z",10)` | — | `10` | — | 0 |
| V10 | fold placeholder _1/_2 | 1 | `>fold((_1-_2),[10,1,2])` | — | `7` | — | 0 |
| V11 | puissances limites | 1 | `>-2^2, 2^-2, 2^3^2, 0^0` | — | `-4 0.25 512 1` | — | 0 |
| V13 | i64::MIN | 1 | `x=-9223372036854775808; >x/-1, x%-1` | — | `9223372036854775808.0 0` | — | 0 |
| V14 | stdin, flux | 2 | `>count(stdin\|?contains(_,"ERROR"))` | stdin `ERROR a\nok\nERROR b\n` | `2` | — | 0 |
| V15 | env, ?? | 2 | `port=num(env("PORT")) ?? 8080; >port` | PORT absent | `8080` | — | 0 |
| V16 | récursion | 1 | `fib(n)=if n<2 {n} else {fib(n-1)+fib(n-2)}; >fib(15)` | — | `610` | — | 0 |
| V17 | sort, unique | 1 | `>sort(unique([5,2,5,1]))` | — | `[1, 2, 5]` | — | 0 |
| V18 | pipe puis addition | 1 | `a=[10,20]; b=1; >a\|(_*10)+b` | — | `[101, 201]` | — | 0 |
| V19 | map sur plage en seq | 1 | `>1..5\|(_*_)` | — | `[1, 4, 9, 16, 25]` | — | 0 |
| V20 | capture par itération, append | 1 | `fs=[]; i:1..3 append(fs,()->i); >fs[0](),fs[1](),fs[2]()` | — | `1 2 3` | — | 0 |
| I01 | condition non booléenne | 1 | `if 1 { >"oui" }` | — | — | `E_TYPE` sur condition | 1 |
| I02 | dépassement | 1 | `>9223372036854775807+1` | — | — | `E_OVERFLOW` sur `+` | 1 |
| I03 | placeholder hors groupe | 1 | `a=[1]; >a\|_*2` | — | — | `E_PLACEHOLDER`, suggestion | 2 |
| I04 | mélange _/_1 | 1 | `>(_+_1)` | — | — | `E_PLACEHOLDER` | 2 |
| I05 | pas nul | 1 | `>1..10..0` | — | — | `E_RANGE` | 1 |
| I06 | longueurs incompatibles | 1 | `>[1,2]+[1,2,3]` | — | — | `E_LENGTH` | 1 |
| I07 | clé absente | 3 | `d={"a":1}; >d["z"]` | — | — | `E_KEY` opérationnelle (1:13) | 1 |
| I08 | i64::MIN // -1 | 1 | `x=-9223372036854775808; >x//-1` | — | — | `E_OVERFLOW` | 1 |
| I09 | littéral trop grand | 1 | `>9223372036854775808` | — | — | `E_LITERAL` | 2 |
| I10 | division par zéro | 1 | `>1/0` | — | — | `E_DIVZERO` | 1 |
| I11 | constante réaffectée | 1 | `const x=1; x=2` | — | — | `E_CONST` | 1 |
| I12 | nom indéfini | 1 | `>inconnu` | — | — | `E_UNDEFINED` | 1 |
| I13a | réaffectation pendant itération | 1 | `a=[1,2]; s=0; i:a { s=s+i; a=[9] }; >s` | — | `3` | — | 0 |
| I13b | mutation pendant itération | 1 | `a=[1,2]; i:a { append(a,3) }` | — | — | `E_MUTATION` | 1 |
| I14 | capacité refusée | 2 | `>read("absent.txt")` embarqué sans fs.read | — | — | `E_CAPABILITY` sur `read` (1:2) | 1 |
| I15 | séparateur manquant | 1 | `x=1 y=2` | — | — | `E_SYNTAX` sur `y` | 2 |
| I16 | séparateur manquant | 1 | `>1 2` | — | — | `E_SYNTAX` sur `2` | 2 |
| P01 | preuve -e | 1 | `zyq -e '2+3*4'` | — | `14` | — | 0 |
| P02 | preuve -e | 1 | `zyq -e '2^32'` | — | `4294967296` | — | 0 |
| P03 | preuve -e | 1 | `zyq -e '+/(2..100..2)^2'` | — | `171700` | — | 0 |
| P04 | preuve -e | 1 | `zyq -e '1..5\|(_*_)'` | — | `[1, 4, 9, 16, 25]` | — | 0 |

## Tests syntaxiques de priorité (lot 1, AST attendu)

| ID | Expression | Parenthésage canonique |
|---|---|---|
| S01 | `a\|f*2+1` | `((a\|f)*2)+1` |
| S02 | `a\|f/2-1` | `((a\|f)/2)-1` |
| S03 | `a\|f-2-1` | `((a\|f)-2)-1` |
| S04 | `a\|f+2*3` | `(a\|f)+(2*3)` |
| S05 | `a\|f*2+3\|g` | `((a\|f)*2)+(3\|g)` |
| S06 | `a+b\|f` | `a+(b\|f)` |
| S07 | `a*b\|f` | `a*(b\|f)` |
| S08 | `1..10\|f` | `(1..10)\|f` |
| S09 | `1..10..2\|f` | `(1..10..2)\|f` |
| S10 | `1+1..10+1\|f` | `(2..11)\|f` |
| S11 | `a=[2,4,6]; >a\|(_*2)*2+1` | sortie `[9, 17, 25]` |

## Tests complémentaires lot 3 (exigibles, au-delà du minimum V09/I07)

| ID | Fonctionnalité | Lot | Programme | Entrées/env | stdout | stderr | Code |
|---|---|---|---|---|---|---|---|
| T3-01 | run sans shell | 3 | `r=run(["printf","%s","a b"]); >r["out"]` | — | `a b` | — | 0 |
| T3-02 | run code non nul | 3 | `r=run(["sh","-c","exit 3"]); >r["code"]` | — | `3` | — | 0 |
| T3-03 | run signal | 3 | `r=run(["sh","-c","kill -TERM $$"]); >r["code"], r["signal"]` | — | `none 15` | — | 0 |
| T3-04 | run sortie plafonnée | 3 | `r=run(["sh","-c","head -c 3000000 /dev/zero"]); >len(r["out"]), r["truncated"]` | — | `1048576 true` | — | 0 |
| T3-05 | run introuvable, `??` | 3 | `>run(["definitely-not-a-program-zyq"]) ?? "spawn-failed"` | — | `spawn-failed` | — | 0 |
| T3-06 | exit CLI | 3 | `zyq -e 'exit(3)'` | — | — | — | 3 |
| T3-07 | expand paresseux, sans exécution | 3 | `zyq expand -e '1..1000000000\|(_*2)'` | — | contient `lazy seq` | — | 0 |
| T3-08 | check valide | 3 | `zyq check -e 'x=1; >x'` | — | — | — | 0 |
| T3-09 | check invalide | 3 | `zyq check -e '>inconnu'` | — | — | `E_UNDEFINED` | 2 |
| T3-10 | REPL scripté | 3 | `1+1` puis `ans` sur `--repl` | — | `2` puis `2` | — | 0 |

## Tests lot 4 (branche `feat/phase1-lot4-embed`)

| ID | Sujet | Statut |
|---|---|---|
| L4-01 | embarquement API Rust, évaluation et conversion de valeurs | `lot4_tests::host_values_are_owned_copies`, `examples/embedding.rs` |
| L4-02 | isolation de deux instances, aucun état partagé | `lot4_tests::instances_are_isolated` |
| L4-03 | consommation mémoire bornée sur flux et séquences | `huge_ranges_are_not_materialized`, 3 M lignes sous 192 Mio |
| L4-04 | destruction de cycles à la fermeture d'instance | `teardown_breaks_collection_cycles` |
| L4-05 | dépassement des limites mémoire, récursion, fuel | `fuel_stops_an_infinite_program`, `deadline_stops_an_infinite_program`, `memory_limit_is_accounted_and_structured`, garde de profondeur |
| L4-06 | `exit()` embarqué sans terminer l'hôte | `exit_in_embedded_mode_does_not_kill_the_host` |

Compléments 4-bis : fuel sur parcours de collection (`E_FUEL`), échéance
déjà expirée (`E_DEADLINE`), limite mémoire aux frontières (`E_MEMORY`),
traversées de valeurs profondes (`E_DEPTH`), `ExitSignal` différé rendu à
l'hôte et honoré par la CLI, intersection requises ∩ accordées.

Convention des diagnostics : ligne et colonne base 1, colonne en points de
code Unicode, offsets UTF-8 début/fin (fin exclue), erreur en fin de fichier
après le dernier caractère, erreur imbriquée sur la sous-expression fautive
la plus interne. Positions attendues complétées progressivement par lot.
État actuel : 40 cas numérotés (lot 1 : 35, lot 2 : 3, lot 3 : 2, lot 4 : 0)
plus S01–S11 au lot 1 et T3-01..T3-10 complémentaires au lot 3 ; ce n'est
pas un plafond.

## Tests D1 capacités CLI (consolidation)

| ID | Sujet | Programme / invocation | Attendu |
|---|---|---|---|
| D1-01 | refus par défaut | `zyq -e '>read(f)'` | `E_CAPABILITY`, code 1 |
| D1-02 | `--allow` explicite | `zyq --allow fs.read -e '>read(f)'` | contenu, code 0 |
| D1-03 | `--deny` prioritaire | `zyq --allow-all --deny env -e 'env("HOME")'` | `E_CAPABILITY`, code 1 |
| D1-04 | manifeste restriction | `zyq --allow-all --manifest caps -e ...` | intersection manifeste |
| D1-05 | manifeste explicite prioritaire, sans repli | `zyq --allow-all --manifest absent script.zyq` | `E_IO`, code 1 |
| D1-06 | manifeste adjacent auto | script + `script.zyq.manifest` | restriction appliquée |
| D1-07 | séparateur `--` | `zyq --allow-all -e '>args()' -- --allow env` | `["--allow", "env"]` |
| D1-08 | capacité inconnue | `zyq --allow nope -e 1` | `E_USAGE`, code 2 |
| D1-09 | REPL, refus par défaut | `zyq --repl` puis `>read(f)` | `E_CAPABILITY` |

## Tests D2 profondeur syntaxique

| ID | Sujet | Entrée | Attendu |
|---|---|---|---|
| D2-01 | 11 constructions imbriquées (200) | parenthèses, listes, dicts, appels, unaires, puissances, blocs, interpolations, else-if, lambdas, itérations | `E_SYNTAX`, code 2, aucun panic/134, en API, CLI, REPL, check et expand |
| D2-02 | niveau modéré (20) | mêmes constructions | parse sans erreur |

## Tests D3 ressources

| ID | Sujet | Programme | Attendu |
|---|---|---|---|
| D3-01 | temporaires cumulés | deux `TemporaryGuard` simultanés | `E_MEMORY` au-delà du plafond, libération au drop |
| D3-02 | matérialisations | `read`, `join`, `replace` sous plafond mémoire | `E_MEMORY` structuré |
| D3-03 | ligne de flux | ligne de 8 Mio + 1 octet | `E_IO`, mémoire bornée |

## Tests D4 CLI et processus

| ID | Sujet | Invocation | Attendu |
|---|---|---|---|
| D4-01 | limites appliquées | `--fuel`, `--memory`, `--deadline` | `E_FUEL`/`E_MEMORY`/`E_DEADLINE`, code 1 |
| D4-02 | validation stricte | valeurs `-1`, `+1`, `1_0`, ` 1`, > u64 | erreur d'usage, code 2 (JSON si `--json`) |
| D4-03 | timeout de run | `--run-timeout` sur enfant direct | `E_TIMEOUT` récupérable par `??`, enfant tué et récupéré |
| D4-04 | descendants et pipes | timeout avec descendant retenant les pipes | retour immédiat sans joindre les lecteurs |
| D4-05 | budget REPL par saisie | `--repl --fuel` et `--repl --deadline` | budget réinitialisé à chaque entrée |

## Tests D6 maintenance

| ID | Sujet | Invocation | Attendu |
|---|---|---|---|
| D6-01 | `set_deadline_after` ne desserre pas | échéance existante expirée puis `set_deadline_after` longue ou non représentable (test historique `deadline_stops_an_infinite_program` renforcé) | `E_DEADLINE` conservée ; candidat plus précoce : resserrement |
| D6-02 | échéance `run` avant spawn | `--run-timeout` sur enfant direct (`d4_run_timeout_releases_resources`, `d4_bis_timeout_returns_without_joining_descendant_pipes`) | échéance calculée avant lancement, enfant tué/récupéré, `E_TIMEOUT` |
| D6-03 | script `.zyq` mordant | `d4_bis_limits_apply_to_script_files` : script `count(1..1000000)` sous `--fuel 4` / `--deadline 1`, puis sans limite | `E_FUEL`/`E_DEADLINE` code 1 avec limites, `1000000` sans limite |
| D6-04 | découpage `interp` | suite complète | 311 tests inchangés, aucun supprimé ni affaibli |
| D6-05 | échéance expirée dès le retour du lancement (D6-bis) | `--run-timeout 0` sur `run(["true"])` dans `d4_run_timeout_releases_resources` | `E_TIMEOUT` déterministe (statut de fin non accepté après expiration), récupérable par `??` |

## Bash compatibility mode (process.run)

- [x] `bash(command)` executes via `bash -c` and returns run()-shaped output (`code/out/err`, plus `signal`/`truncated` when applicable).
- [x] `bash_file(path,args)` executes via `bash -- <path> <args...>` (args passed separately, no shell interpolation).
- [x] `bash_available()` reports Bash launchability.
- [x] All three require `process.run` capability (denied without permission).
- [x] `bash_available()` does not bypass permission policy.
- [x] Manifest restriction denies bash when `process.run` is not granted.
- [x] `--deny process.run` takes priority over allow-all.
- [x] Arguments with spaces/special chars preserved; path starting with `-` handled (`bash --`).
- [x] Non-zero exit code and stderr are preserved.
- [x] Missing Bash interpreter yields clean launch error (`E_IO`); `bash_available()` returns false in that case.
