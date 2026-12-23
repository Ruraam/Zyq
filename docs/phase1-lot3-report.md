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
