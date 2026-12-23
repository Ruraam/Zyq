# ZYQ phase 1, lot 3 — dictionnaires, expand/check, REPL, run/exit

Statut : lot 3 implémenté et qualifié sur `feat/phase1-lot3-dicts-tools`,
sans fusion, tag, release, publication de crate ni lot 4.

- SHA initial (base vérifiée) : `cf536f939c89f6cd0f9004b8180383e02ad3a4a4`
- SHA du commit d'implémentation (3A–3E) :
  `9f98ba0d28396b2053499917872f5010ecaf6bb8`
- Head final : le commit qui contient ce rapport (voir `git log`).

Les sous-étapes 3A à 3E partagent le commit d'implémentation : les
couches hôte, bibliothèque, CLI et diagnostics sont interdépendantes ; les
découper en commits non compilables aurait nui à la traçabilité.

## 3A — dictionnaires complets

Réalisé : littéraux `{...}` en ordre d'insertion, `get(d,k,defaut)`,
`keys/values/items`, `group_by`, clés none/bool/int/float/str, `1` = `1.0`,
`-0.0` = `0.0`, NaN refusé (`E_KEY_TYPE`), clé absente `E_KEY`
opérationnelle et récupérable, `get` avec défaut sans erreur, égalité
structurelle sans ordre et sûre sur les cycles, copie superficielle,
affichage `{...}` des cycles, mutation pendant itération `E_MUTATION`,
aliasing.

Preuves réelles (release) :

```
$ zyq -e 'd={"a":1}; >get(d,"z",10)'
10
$ zyq -e 'd={"a":1}; >d["z"]'
E_KEY: key z not found in dictionary
```

Cohérence égalité/clés testée aux frontières numériques :

- `d={9007199254740992:"a"}; d[9007199254740992.0]` → `a`
- `d={9007199254740993:"a"}; d[9007199254740992.0]` → `E_KEY` (jamais fusionnés)
- `d={-9223372036854775808:"a"}; d[-9223372036854775808.0]` → `a`
- `d={9223372036854775807:"a"}; get(d,9223372036854775808.0,"missing")` → `missing`
- `d={1:"a",1.0:"b"}` → une seule clé `1`, valeur `b`, position conservée
- cycles : deux dictionnaires `{self:self}` distincts sont égaux, l'ajout
  d'une valeur différente les rend inégaux, affichage `{"self": {...}}`
- alias : `e=d; e["b"]=2` visible via `d`
- `i:d { d["b"]=2 }` → `E_MUTATION`

La recherche de clé reste linéaire (correcte, mais pas la moyenne O(1) du
tableau normatif) : aucune prétention de performance en phase 1.

## 3B/3C — `expand` et `check`

`zyq expand` affiche une forme dépliée en S-expressions et un plan :
propriétés `static` ou `value-dependent`, complexité `unknown` quand elle
n'est pas démontrable, jamais devinée. Il n'exécute jamais le programme
(test avec `write` et fonction utilisateur : aucun fichier créé).

Exemple réel :

```
$ zyq expand -e '>1..1000000000|(_*2)'
# 1
form: (emit (pipe-map (range 1 1000000000) (lambda (_) (mul _ 2))))
plan:
  - [static] pipe map over range: lazy seq, O(1) extra memory, elements pulled on demand
  - [static] range: lazy, O(1) length/index, O(1) memory while iterating
  - [static] lambda/function stage: O(1) creation, body runs per element
```

`zyq check` analyse syntaxe, portées, hissage, `const`, `return`/`break`
hors contexte et capacités déclarées, sans rien exécuter. Les capacités
réellement utilisées ne sont observables qu'à l'exécution : `check` ne le
prétend pas. Sortie 0 si propre, 2 si diagnostics, 1 pour usage/E/S.
Diagnostics texte et JSON cohérents.

```
$ zyq check -e 'x=1; f(n)=n+x; >f(2)'        → exit 0
$ zyq check -e '>inconnu'                     → E_UNDEFINED, exit 2
$ zyq --manifest caps.txt check -e 'env("HOME")'
E_CAPABILITY: capability `env` is required but not declared   (exit 2)
```

## 3D — REPL

`zyq` sans argument sur un terminal démarre le REPL ; `--repl` le force
(tests scriptés et pipelines). Chaque entrée complète est exécutée et sa
dernière valeur non `none` est affichée et placée dans `ans`. Une erreur
conserve la session, ses variables et ses fonctions. Les blocs multilignes
incomplets sont poursuivis ; une erreur de syntaxe réelle vide seulement
l'entrée courante. Sans terminal ni `--repl`, `zyq` affiche l'usage et sort
2 ; en `--repl` non interactif, aucun prompt parasite. Dans le REPL,
`stdin` est réservé à l'entrée du REPL et donc indisponible comme flux.

Transcript réel :

```
$ printf 'x=1\nx+1\nans\nf(n)={\n n+1\n}\nf(2)\n@bad\nx\n' | zyq --repl
2
2
3
E_SYNTAX: unexpected character `@`
1
```

Règles de `ans` : mise à jour seulement après une expression finale de
valeur non `none` ; une affectation, un `>` ou une erreur la laissent
intacte.

## 3E — `run` et `exit`

`run(argv)` sans shell : aucun découpage ni interprétation. Résultat
`{"code","out","err"}`, `"signal"` si l'enfant est tué par signal,
`"truncated":true` au-delà de 1 Mio capturé par canal. Les deux canaux sont
vidés concurremment jusqu'à la fin de l'enfant, y compris après le
plafond. stdin de l'enfant est vide (`Stdio::null`). Échec de lancement =
erreur opérationnelle récupérable par `??`. Capacité dédiée `process.run`,
refus non récupérable. `exit(code)` termine le processus CLI avec le code
demandé (0–255) ; embarqué, il lève `E_EXIT` jusqu'à l'API publique du
lot 4.

```
$ zyq -e 'r=run(["printf","%s","a b; $(echo nope)"]); >r["out"], r["code"]'
a b; $(echo nope) 0
$ zyq -e 'r=run(["sh","-c","kill -TERM $$"]); >r["code"], r["signal"]'
none 15
$ zyq -e 'r=run(["sh","-c","head -c 3000000 /dev/zero"]); >len(r["out"]), r["truncated"]'
1048576 true
$ zyq -e '>run(["definitely-not-a-program-zyq"]) ?? "spawn-failed"'
spawn-failed
$ zyq -e '>1; exit(3); >2'   → stdout 1, code 3
```

Test anti-interblocage : enfant écrivant 3 Mio sur stdout et 3 Mio sur
stderr ; `run` revient, les deux canaux sont plafonnés à 1 Mio et
`truncated` vaut `true`.

## Interfaces choisies (à valider)

- Format `expand` : S-expressions dépliées + faits `[static]` /
  `[value-dependent]` ; aucune garantie de stabilité au-delà du lot 3.
- `check` : sortie 0/2 (2 = diagnostics statiques, même si le code du
  diagnostic est un code d'exécution comme `E_UNDEFINED`).
- REPL : `--repl`, `ans` mis à jour seulement sur valeur finale non
  `none`, `stdin` réservé au REPL, sans terminal = usage 2 sauf `--repl`.
- `run` : plafond 1 Mio par canal, `truncated` global, stdin enfant vide,
  UTF-8 invalide de l'enfant remplacé (lossy).
- `exit` : code 0–255, CLI seulement ; `E_EXIT` embarqué.

## Validation finale (sorties réelles)

```
cargo fmt --all -- --check        → exit 0, aucune sortie
cargo clippy --workspace --all-targets -- -D warnings → propre
cargo test --workspace           → 168/168
cargo test --workspace --release → 168/168
cargo build --release            → OK
```

Détail ARM64 : 60 CLI, 57 core, 12 capacités, 39 sémantique. Les 149 tests
précédents sont conservés ; 19 nouveaux, aucun supprimé ni affaibli. Les
cas normatifs des lots 1 et 2 et V09/I07 restent verts.

## Qualification x86-64

Cible `x86_64-unknown-linux-musl` sous `qemu-x86_64` :

```
zyq-core unittests        57 passed
zyq-std capabilities.rs   12 passed
zyq-std semantics.rs     39 passed
                         108 tests x86-64, 0 échec

zyq build x86-64         → OK
qemu-x86_64 zyq -e 'd={"a":1}; >get(d,"z",10)' → 10
qemu-x86_64 zyq -e 'f(n)=if n==0 {0} else {f(n-1)}; >f(10)' → 0
printf 'x=1\nx+1\nans\n' | qemu-x86_64 zyq --repl → 2 puis 2
qemu-x86_64 zyq expand -e '1..10|(_*2)' → plan paresseux
qemu-x86_64 zyq check -e 'x=1; >x' → exit 0
```

Les tests CLI complets ne sont pas exécutés sous x86-64 : ils relancent le
binaire sans binfmt/qemu enregistré. ARM64 couvre la suite complète ; ARMv7
reste à qualifier.

## Binaire ARM64 final

- Taille : `1 310 520` octets.
- Dépendances : `libc`, `libm`, `libgcc_s` ; aucune crate externe, aucun
  `unsafe`.
- SHA-256 : `e3412061937c1f2c88441c1bba5d56c56dcc549064574e7b76cfad5d4eeb2f49`.

## Limites restantes

- `run` : processus bloquants non interrompus, descendants de l'enfant non
  contrôlés, aucune sandbox (l'hôte exécute avec les droits de l'utilisateur),
  capture plafonnée, UTF-8 invalide remplacé, stdin enfant vide.
- `exit` embarqué : `E_EXIT` en attendant l'ExitSignal public du lot 4.
- REPL : `stdin` réservé au REPL ; pas de pty/historique/édition de ligne.
- `expand` est syntaxique (complexité inconnue hors formes analysées) ;
  `check` est statique (capacités réellement utilisées non observables).
- Recherche de clé de dictionnaire linéaire (pas de moyenne O(1)).
- Garde de profondeur (TEST-01), arène O(n) (ARCH-01), profondeur
  syntaxique 128, `write` non atomique, pas de sandbox de chemins : limites
  antérieures inchangées.
- ARMv7 non exécuté.

Audits indépendants de Muse et ChatGPT, puis validation de Rom, requis
avant toute fusion. Aucun lot 4 engagé.

## Lot 3-bis — corrections des audits Muse et ChatGPT

Corrections ciblées du 2026-12-23.

- Base vérifiée : head `7dbb275a54b5a29013a982b0a927760fb0ebf99c`.
- SHA du commit de correction : `d10bf84169e91cd35044c33d0ec8561ed31cb255`.
- Head final : le commit qui contient cette mise à jour du rapport.

### BUG-08 — capacités contournées dans le REPL

Le REPL reçoit désormais les capacités réellement accordées (manifeste
compris) au lieu d'accorder tout. Refus non récupérables par `??` pour
`read`, `run`, `env`, `args` ; avec un manifeste `fs.read`, `read` fonctionne.

### BUG-09 — check et exécution cohérents

`break`/`continue` dans une fonction ne voient plus la boucle englobante.
Les captures avant déclaration sont acceptées par `check` si le nom est
déclaré quelque part dans le programme ; un nom déclaré nulle part reste
`E_UNDEFINED`. Sémantique documentée EN/FR.

```
$ zyq check -e 'f()=x
x=1
>f()'          → exit 0   (exécution : 1)
$ zyq check -e 'i:1..1 { f()={break}; f() }' → E_BREAK, exit 2
$ zyq -e 'i:1..1 { f()={break}; f() }'       → E_BREAK, exit 1
```

### BUG-10 — plans expand

Une primitive redéfinie par le programme n'est plus supposée native :
`sort(x)=x; >sort(42)` et `lines(x)=[1,2]; >lines("u")|(_*2)` sont
`value-dependent`/`unknown`. `get` affiche sa complexité réelle linéaire.

```
$ zyq expand -e '>get({"a":1},"a",0)'
  - [static] call get: eager, O(n) linear key search in the current implementation
```

### BUG-11 — stdout fermé

`--repl` et `expand` traitent `E_BROKEN_PIPE` : sortie propre, silencieuse,
code 0. Testé par `bash`/`PIPESTATUS` sur des sorties volumineuses.

### BUG-12 — clés bool et int

L'identité de clé est d'abord typée : `true` et `1` coexistent, tandis que
`1`=`1.0` et `-0.0`=`0.0` restent la même clé. `get(d,1,99)`, `1 in d`,
`group_by([true,1],(_))`, `unique([true,1])` et l'égalité de dictionnaires
sont cohérents ; `true==1` reste `E_TYPE`.

```
$ zyq -e 'd={}; d[true]=1; d[1]=2; >d[true], d[1], get(d,true,0), get(d,1,0)'
1 2 1 2
$ zyq -e '>group_by([true,1],(_)), unique([true,1])'
{true: [true], 1: [1]} [true, 1]
```

### Compléments REPL

- Entrée incomplète à EOF : diagnostic et code 2, plus d'abandon silencieux.
- Un diagnostic garde la source de l'entrée ayant défini la fonction
  fautive : plus de mélange d'offsets entre entrées.

```
$ printf 'f()={\n >missing\n}\nf()\n' | zyq --repl
E_UNDEFINED: undefined name `missing`
 --> 2:3
  |
2 |  >missing
```

### Validation finale (sorties réelles)

```
cargo fmt --all -- --check        → exit 0
cargo clippy --workspace --all-targets -- -D warnings → propre
cargo test --workspace           → 181/181
cargo test --workspace --release → 181/181
cargo build --release            → OK
```

Détail ARM64 : 66 CLI, 63 core, 12 capacités, 40 sémantique. Les 168 tests
précédents sont conservés ; 13 nouveaux, aucun supprimé ni affaibli.

### Qualification x86-64

Sous `qemu-x86_64` (musl) : 63 tests core, 12 capacités, 40 sémantique, soit
**115 tests x86-64** sans échec ; binaire CLI x86-64 reconstruit et
smoke-testé (clés bool/int, `expand` honnête, `check` sur capture avant).
Les tests CLI complets restent ARM64 (relance du binaire sans binfmt).
ARMv7 reste à qualifier.

### Binaire ARM64

- Taille : `1 314 400` octets.
- Dépendances : `libc`, `libm`, `libgcc_s` ; aucune crate externe, aucun
  `unsafe`.
- SHA-256 : `c2fe077cffe07fa182d0c21bd5a4d39e59741957d017e0e77486e7208e9c2823`.

### Limites restantes

Inchangées : recherche de clé linéaire, `run` sans sandbox ni contrôle des
descendants, `expand` syntaxique, `check` statique (captures avant
résolues de façon conservatrice), garde de profondeur, arène O(n), ARMv7
non exécuté. Le REPL signale désormais une entrée incomplète à EOF avec le
code 2.

## Lot 3-bis final — résidus BUG-10 et fermetures imbriquées

Corrections ciblées du 2026-12-23.

- Base vérifiée : head `f164fe731acc030d22c4d01a217dcae0e64618ec`.
- `main` a avancé de `cf536f9` à `ebe85a6` (README uniquement, poussé par
  Muse sur demande de Rom) : cette évolution est préservée pour la future
  fusion, aucun écrasement, et `main` n'a pas été touchée ici.
- SHA du commit de correction : `224718d5acbb87927393d2b4bb07ee76829eaf47`.
- Head final : le commit qui contient cette mise à jour du rapport.

### BUG-10 résiduel — complexités d'indexation

`expand` distingue désormais l'index entier, le masque booléen et la
tranche, au lieu d'annoncer O(1) dans tous les cas :

```
>[1,2,3][1]                 → [static] index on list with an int: O(1)
>[1,2,3][[true,false,true]]  → [static] index on list with a bool mask: O(n) scan, O(k) result allocation
>[1,2,3][1..2]               → [static] index on list with a range: O(k) slice, O(k) result allocation
```

Forme de base ou d'indice inconnue : `value-dependent`, jamais une
complexité devinée.

### REPL — origine des diagnostics des fermetures imbriquées

Les corps de fonctions sauvegardent et restaurent `current_source` : une
fermeture créée dans une fonction hérite de la source de l'entrée qui a
défini cette fonction, pas de l'entrée courante. La sortie sur erreur
restaure aussi l'état.

```
$ printf 'f()=()->missing\ng=f()\ng()\n' | zyq --repl
E_UNDEFINED: undefined name `missing`
 --> 1:9
  |
1 | f()=()->missing
  |         ^
```

JSON : `"span":{"start":8,"end":15,"line":1,"column":9,...}`, cohérent
avec l'entrée de définition.

### Test hermétique

`bug08_repl_honors_granted_capabilities` n'utilise plus `/etc/hostname` :
un fichier temporaire au contenu connu est créé par le test, et l'assertion
reste stricte (contenu exact).

### Validation finale (sorties réelles)

```
cargo fmt --all -- --check        → exit 0
cargo clippy --workspace --all-targets -- -D warnings → propre
cargo test --workspace           → 183/183
cargo test --workspace --release → 183/183
cargo build --release            → OK
```

Détail ARM64 : 67 CLI, 64 core, 12 capacités, 40 sémantique. Les 181 tests
précédents sont conservés ; 2 nouveaux, aucun supprimé ni affaibli.

### Qualification x86-64

Sous `qemu-x86_64` (musl) : 64 tests core, 12 capacités, 40 sémantique,
soit **116 tests x86-64** sans échec ; binaire CLI x86-64 reconstruit et
smoke-testé (masque/tranche dans `expand`, origine des fermetures dans le
REPL). Les tests CLI complets restent ARM64 (relance du binaire sans
binfmt). ARMv7 reste à qualifier.

### Binaire ARM64

- Taille : `1 314 544` octets.
- Dépendances : `libc`, `libm`, `libgcc_s` ; aucune crate externe, aucun
  `unsafe`.
- SHA-256 : `a36dd4ecd7da9f4d86dd468a2de805843fd1b73db26eb0ed5a0f6402ad3507a0`.

### Limites restantes

Inchangées : recherche de clé linéaire, `run` sans sandbox ni contrôle des
descendants, `expand` syntaxique, `check` statique et conservateur sur les
captures avant, garde de profondeur, arène O(n), ARMv7 non exécuté.

## Étiquette de complexité des tranches de liste (audit final)

Correction du 2026-12-23, réserve mineure de l'audit final ChatGPT
confirmée par Muse dans le code.

- Base vérifiée : `cb32c6c84df056bc219c9cb9e8f9ec0d0b88e546`.
- `main` à `ebe85a6` (README), non touchée et à préserver à la fusion.
- SHA du commit de correction : `95db17181fdd079270322a32d739253736691c93`.
- Head final : le commit qui contient cette mise à jour du rapport.

`index_value()` clone la liste entière (`list_snapshot`) avant de
sélectionner une tranche. `expand` annonce donc le coût réel :

```
$ zyq expand -e '>[1,2,3][1..2]'
  - [static] index on list with a range: O(n+k) time and O(n+k) extra memory (whole-source snapshot plus result)
```

Aucun changement de comportement, aucune optimisation. Le test associé
vérifie `O(n+k) time`, `O(n+k) extra memory` et l'absence de l'ancienne
étiquette `O(k) slice`.

### Validation finale (sorties réelles)

```
cargo fmt --all -- --check        → exit 0
cargo clippy --workspace --all-targets -- -D warnings → propre
cargo test --workspace           → 183/183
cargo test --workspace --release → 183/183
cargo build --release            → OK
```

Les 183 tests existants sont conservés (aucun test supprimé ni affaibli).

### Qualification x86-64

Sous `qemu-x86_64` (musl) : 64 core, 12 capacités, 40 sémantique, soit
**116 tests x86-64** sans échec ; binaire CLI x86-64 reconstruit et
smoke-testé sur l'étiquette corrigée. ARMv7 reste à qualifier.

### Binaire ARM64

- Taille : `1 314 544` octets.
- Dépendances : `libc`, `libm`, `libgcc_s` ; aucune crate externe, aucun
  `unsafe`.
- SHA-256 : `68c192a4266fcecd7950a92c827450c73d2f39af73411073b51ae3f31fa35875`.

### Limites restantes

Inchangées. Dette d'implémentation consignée pour la phase d'optimisation :
l'indexation par tranche (et par masque) clone la collection source
entière avant sélection ; l'étiquette de `expand` reflète maintenant ce
coût. Recherche de clé linéaire, `run` sans sandbox, `expand` syntaxique,
`check` statique, garde de profondeur, arène O(n), ARMv7 non exécuté.
