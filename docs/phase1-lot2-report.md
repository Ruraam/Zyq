# ZYQ phase 1, lot 2 — flux, stdin, fichiers, capacités, ??, JSON

Statut : lot 2 implémenté et qualifié sur `feat/phase1-lot2-streams`, sans
fusion, tag, release, publication de crate ni lot 3.

- SHA initial (base vérifiée) : `26c71a937e4765752b23608a2c92bfbb117ce50c`
- SHA du commit d'implémentation (2A–2E) :
  `93fe597b0a091648293542f42e43a3675f4ca4d1`
- Head final : le commit qui contient ce rapport (voir `git log`).

Les sous-étapes 2A à 2E sont livrées dans un même commit cohérent : les
couches hôte, flux, capacités et diagnostics sont interdépendantes ; les
découper en commits qui ne compilent pas aurait été moins traçable.

## 2A — flux et stdin

- `Value::Stream` : handle partagé à consommation unique. Toute copie de la
  valeur avance la même source ; `first(s)` deux fois rend deux éléments
  successifs.
- Chaînage paresseux `map`/`filter`/`take`/`drop` sans matérialisation ;
  `take(0,s)` ne tire rien ; `take/any/all` laissent le reste du flux.
- Fermeture déterministe à épuisement, sur erreur (`E_STREAM_CLOSED`
  ensuite) ou à l'abandon de la dernière référence. Un flux temporaire est
  fermé après l'arrêt anticipé ; un flux conservé reste ouvert.
- `stdin` et `lines(path)` rendent des lignes sans `\n`/`\r\n` ; lignes
  vides rendues ; dernière ligne sans terminateur rendue ; UTF-8 invalide =
  `E_IO` explicite.
- `lines` ouvre paresseusement : `s=lines("absent") ?? []` garde un flux en
  erreur différée, `count(lines("absent")) ?? 0` récupère le `E_IO` au
  tirage.
- `zyq -` lit le programme sur stdin : le flux `stdin` est alors
  indisponible (`E_CAPABILITY`, message explicite).

Preuves brutes (release) :

```
$ printf 'a\nERROR x\nb\nERROR y\n' | zyq -e '>count(stdin|?contains(_,"ERROR"))'
2
$ printf 'a\nb\n' | zyq -e '>first(stdin), first(stdin)'
a b
$ printf 'a\nb\n' | zyq -e '>count(take(0,stdin)), first(stdin)'
0 a
$ yes ERROR | timeout 5 zyq -e '>count(take(100,stdin))'
100
$ zyq -e 'p="/etc/hostname"; i:1..2000 { first(lines(p)) }; >len(list_dir("/proc/self/fd"))'
4
```

Preuve mémoire : producteur externe progressif, limite appliquée au seul
processus ZYQ.

```
$ yes ERROR | head -n 3000000 | (ulimit -v 196608; exec zyq -e '>count(stdin|?contains(_,"ERROR"))')
3000000
$ yes ERROR | head -n 3000000 | (ulimit -v 196608; exec zyq -e '>len(list(stdin))')
memory allocation of 48 bytes failed
Aborted (exit 134)
```

La même limite de 192 Mio laisse passer 3 millions de lignes en flux mais
fait échouer leur matérialisation : le comportement prouve le traitement
ligne par ligne, pas une affirmation.

Cas de fiabilité couverts : lignes vides, dernière ligne sans saut, CRLF,
UTF-8 invalide, ligne de 1 Mio, lectures partielles (stdin écrit en deux
morceaux), fermeture effective des descripteurs sur 2000 ouvertures.

## 2B — fichiers et environnement

`read(path)`, `write(path,data)`, `list_dir(path)`, `env(name)`, `args()`.
`write` est **non atomique** (création/troncature puis écriture), documenté.
`list_dir` rend les noms triés. `env` absent = `E_ENV` opérationnel.
Chemins relatifs/absolus, symlinks, traversée de répertoires et écritures
dans un répertoire inexistant testés (E_IO structuré et localisé).

`zyq -` et les scripts shebang (`#!/chemin/zyq`) sont exécutés de bout en
bout.

## 2C — ?? et erreurs récupérables

- Récupérés : `none`, E/S (`E_IO`), conversion (`E_CONVERT`), clé/index
  absent (`E_KEY`, `E_INDEX`), variable d'environnement absente (`E_ENV`).
- Jamais récupérés : type, arité, nom indéfini, dépassement, division par
  zéro, capacité refusée.
- Diagnostic supprimé conservé dans `last_error()`.
- Associativité à droite et paresse démontrées (le rhs n'est évalué que si
  le lhs vaut `none` ou échoue en opérationnel).
- Une erreur de capacité différée pendant la consommation d'un flux n'est
  pas récupérée.

## 2D — capacités

- Requises / accordées / utilisées distinctes et observables.
- Noms : `fs.read`, `fs.write`, `env`, `args`, `stdin`.
- Sans manifeste : la CLI accorde tout. Embarqué : calcul pur, hôte absent.
- Manifeste déclaratif : `--manifest <fichier>` ou `<script>.manifest`
  découvert automatiquement. Il ne peut que restreindre.
- Refus = `E_CAPABILITY` non récupérable.
- `zyq-core` reste sans E/S implicite : l'hôte est une interface
  (`Host`, `LineSource`), la CLI l'implémente.

## 2E — diagnostics JSON

`--json` rend sur stderr : `code`, `message`, `phase`, `span` (offsets
UTF-8 début/fin, ligne/colonne base 1 en points de code, fin exclue) et
`suggestion`. Rendu texte et JSON partagent le même Span. Échappement
vérifié pour guillemets, antislashs, sauts de ligne, tabulations, caractères
de contrôle et Unicode. Chaque JSON produit par les tests CLI est validé
syntaxiquement par un parseur JSON minimal ; stdout reste vide.

Exemple réel :

```
{"code":"E_SYNTAX","message":"expected a separator (newline or `;`) between statements","phase":"syntax","span":{"start":3,"end":4,"line":1,"column":4,"end_line":1,"end_column":5},"suggestion":null}
```

Positions complétées : I14 `E_CAPABILITY` sur `read` en 1:2 (matrice et
corpus).

## Validation finale (sorties réelles)

```
cargo fmt --all -- --check
(exit 0, aucune sortie)

cargo clippy --workspace --all-targets -- -D warnings
    Checking zyq-core v0.1.0
    Checking zyq-std v0.1.0
    Checking zyq-cli v0.1.0
    Finished `dev` profile ...

cargo test --workspace
  zyq-cli  tests/cli.rs          38 passed
  zyq-core unittests            51 passed
  zyq-std  tests/capabilities.rs 10 passed
  zyq-std  tests/semantics.rs    37 passed

cargo test --workspace --release
  zyq-cli  tests/cli.rs          38 passed
  zyq-core unittests            51 passed
  zyq-std  tests/capabilities.rs 10 passed
  zyq-std  tests/semantics.rs    37 passed

cargo build --release
    Finished `release` profile [optimized] target(s)
```

**136 tests** debug et release (100 tests du lot 1 conservés, 36 nouveaux).
Aucun test existant supprimé ni affaibli ; les 46 cas normatifs du lot 1 et
les cas lot 2 V14, V15, I14 restent verts.

## Binaire

Cible : `aarch64-unknown-linux-gnu` (Debian 13 proot, ARM64).

- Taille : `1 140 656` octets (environ 1,1 Mio), non strippé.
- Dépendances dynamiques : `libc.so.6`, `libm.so.6`, `libgcc_s.so.1` et le
  chargeur ELF. `libfastpath.so` vient de l'environnement omalauncher/proot,
  pas de ZYQ.
- Aucune dépendance de crate externe (`Cargo.lock` : `zyq-core`,
  `zyq-std`, `zyq-cli` uniquement), aucun `unsafe`.
- SHA-256 : `1d2e095e1a78c506edf5c71c7ac883e181b1b9da6f8be4553ecf1c4e3f760a4f`

## Écarts, anomalies et limites restantes

- Pas de bac à sable de chemins : la CLI n'applique aucune restriction de
  chemin au-delà des permissions du système ; le manifeste ne restreint que
  des classes de capacités. Aucune prétention de sandbox complète.
- Les interruptions de lecture autres qu'un flux coupé ne sont pas
  simulées ; les lectures partielles le sont.
- L'arithmétique vectorielle directe sur un flux (`stream + 1`) n'est pas
  fusionnée en v1 : `E_TYPE`, à écrire `s|(_+1)`. Documenté dans la
  spécification EN/FR.
- SIGINT repose sur la disposition par défaut du signal (code 130 observé) ;
  aucun nettoyage applicatif n'est promis.
- `write` non atomique, documenté.
- Garde de profondeur fondée sur un budget d'appels (TEST-01), profondeur
  syntaxique 128, arène O(n) documentée (ARCH-01).
- Cible 32 bits ARMv7 non exécutée ici ; les conversions `usize` ont été
  auditées et bornées.
- Hors lot 2 : dictionnaires complets, `expand`/`check`/REPL/`run`
  (lot 3), API embarquable publique et durcissement mémoire (lot 4).

## Lot 2-bis — BUG-05, BUG-06, BUG-07

Corrections ciblées du 2026-12-23, dans la continuité du lot 2.

- Base vérifiée : head `757640c50fe6b87ab3ffad243b31461baabc6ba9`.
- SHA du commit de correction : `d96153222f89baa3b0d2392f01052c4abe558f62`.
- Head final : le commit qui contient cette mise à jour du rapport.

### BUG-05 — fermeture des flux après erreur de transformation

Toute erreur pendant le tirage d'un flux dérivé ferme désormais ce flux :
les tirages suivants sont `E_STREAM_CLOSED` et la chaîne source est libérée.
L'épuisement libère aussi la chaîne. Une source encore référencée ailleurs
reste ouverte et garde sa position. Les chaînes `map`, `filter`, `take`,
`drop`, les alias partagés et des milliers de flux dérivés en erreur sont
testés, y compris la fermeture des descripteurs (`/proc/self/fd` reste à 4
après 2000 itérations).

```
$ printf 'x\n42\n' | zyq -e 's=stdin|num; >first(s) ?? 0; >first(s)'
0
E_STREAM_CLOSED: stream is closed after an error
 --> 1:3
(exit 1)

$ printf 'x\n42\n' | zyq -e 'base=stdin; s=base|num; >first(s) ?? 0; >first(base)'
0
42
```

### BUG-06 — localisation des erreurs différées

Convention documentée EN/FR : erreur différée localisée sur l'expression
qui a créé le flux si elle existe (`lines(path)`), sinon sur l'appel qui
consomme (`count(stdin)`). `E_STREAM_CLOSED` suit la même règle.

```
$ printf 'ok\n\xff' | zyq --json -e 'x=1; >count(stdin)'
{"code":"E_IO","message":"invalid UTF-8 in `<stdin>` at line 2","phase":"runtime","span":{"start":6,"end":18,"line":1,"column":7,"end_line":1,"end_column":19},"suggestion":null}

$ printf 'x\n42\n' | zyq --json -e 's=stdin|num; >first(s) ?? 0; >first(s)'
0
{"code":"E_STREAM_CLOSED",...,"span":{"start":2,"end":11,"line":1,"column":3,...}}
```

### BUG-07 — diagnostics JSON des erreurs d'usage

Avec `--json`, les erreurs d'usage produisent `E_USAGE` en JSON sur stderr,
code de sortie 2, stdout vide.

```
$ zyq --json -e
{"code":"E_USAGE","message":"zyq: -e requires a program","phase":"syntax","span":{"start":0,"end":0,"line":1,"column":1,"end_line":1,"end_column":1},"suggestion":null}
(exit 2)
```

### Validation (sorties réelles)

```
cargo fmt --all -- --check        → exit 0, aucune sortie
cargo clippy --workspace --all-targets -- -D warnings → propre
cargo test --workspace           → 146/146 (44 CLI, 55 core, 10 capacités, 37 sémantique)
cargo test --workspace --release → 146/146
cargo build --release            → OK
```

10 nouveaux tests, aucun des 136 existants supprimé ni affaibli ; les 46 cas
normatifs du lot 1 et V14/V15/I14 restent verts.

### Binaire

- Taille : `1 141 056` octets.
- Dépendances : `libc`, `libm`, `libgcc_s` (aucune crate externe, aucun
  `unsafe`).
- SHA-256 : `0477a99dad4946889d682b8b53c3b7364aab2767a36ece362ff87e4a36849555`.

Limites restantes : inchangées (pas de bac à sable de chemins, arithmétique
directe sur flux non fusionnée, interruptions de lecture non simulées,
`write` non atomique, garde de profondeur et arène O(n) documentées,
ARMv7 non exécuté).

## Clôture lot 2 — résidu BUG-06

Correction finale du 2026-12-23.

- Base vérifiée : head `856e22c4ed47f222a2d66bbc3878b3f0acd926e1`.
- SHA du commit de correction : `70713ad57d2ca5b9773533fd0454df8b37a472a3`.
- Head final : le commit qui contient cette mise à jour du rapport.

### Résidu corrigé

La localisation couvrait les appels natifs mais pas les chemins d'exécution
des boucles et des réductions. Désormais :

- boucle d'itération : erreur de tirage localisée sur l'expression source ;
- réduction `+/`/`*/` : erreur localisée sur l'expression de réduction ;
- chaînes dérivées : localisation sur le span de la chaîne avant
  propagation ;
- pipelines imbriqués, affichage et interpolation : même convention ;
- `Diagnostic::localize` ne remplace jamais un span déjà renseigné
  (test unitaire dédié).

Sorties réelles (release) :

```
$ printf 'ok\n\xff' | zyq --json -e 'x=1; i:stdin { >i }'
ok
{"code":"E_IO",...,"span":{"start":7,"end":12,"line":1,"column":8,"end_line":1,"end_column":13}}

$ printf '1\n\xff' | zyq --json -e 'x=1; >+/(stdin|num)'
{"code":"E_IO",...,"span":{"start":9,"end":18,"line":1,"column":10,"end_line":1,"end_column":19}}
```

### Validation ARM64 (cinq commandes)

```
cargo fmt --all -- --check        → exit 0, aucune sortie
cargo clippy --workspace --all-targets -- -D warnings → propre
cargo test --workspace           → 149/149 (45 CLI, 57 core, 10 capacités, 37 sémantique)
cargo test --workspace --release → 149/149
cargo build --release            → OK
```

146 tests du lot 2-bis conservés, 3 nouveaux, aucun supprimé ni affaibli.

### Qualification x86-64

Cible `x86_64-unknown-linux-musl` (statique), exécutée sous `qemu-x86_64` :

```
cargo test -p zyq-core -p zyq-std --target x86_64-unknown-linux-musl
  zyq-core  unittests          57 passed
  zyq-std   capabilities.rs    10 passed
  zyq-std   semantics.rs       37 passed
  (104 tests x86-64, 0 échec)

cargo build -p zyq-cli --target x86_64-unknown-linux-musl → OK
qemu-x86_64 …/zyq -e '2+3*4'                              → 14
printf 'a\nERROR\nb\n' | qemu-x86_64 …/zyq -e '>count(stdin|?contains(_,"ERROR"))' → 1
qemu-x86_64 …/zyq -e 'a=[2,4,6]; >a|(_*2)*2+1'            → [9, 17, 25]
```

Les tests CLI complets ne sont pas exécutés sous x86-64 : ils relancent le
binaire sans binfmt/qemu enregistré. La qualification x86-64 couvre donc
104 tests en processus et un smoke test CLI réel ; ARM64 couvre la suite
complète. ARMv7 reste à qualifier.

### Binaire ARM64 final

- Taille : `1 140 872` octets.
- Dépendances : `libc`, `libm`, `libgcc_s` ; aucune crate externe, aucun
  `unsafe`.
- SHA-256 : `1093ca51d67443b32a001afc19e57b4e338b756fbe849689ea624d6b251d17ac`.

### Critères de clôture

Conformité fonctionnelle, non-régression, qualification technique et
documentation sont couvertes par ce rapport. Le commit final est poussé sur
la branche dédiée ; les audits indépendants de Muse et ChatGPT, puis la
validation de Rom, restent nécessaires avant toute fusion. Aucun lot 3
n'est engagé.
