# ZYQ phase 2B, sous-lot B2 — chaînes de caractères

Statut : B2 implémenté et qualifié sur `feat/phase2b-b2-strings`. B3–B5 ne
sont pas engagés.

- Base vérifiée : `main` = `6b29aa740f3f100d1fff024f32349d6df9cbb823`
  (fusion B1 `2fda427` + README).
- SHA du commit d'implémentation :
  `2cd3f9aa8efd9de7550fe9843f324cf44a41cd1c`.
- Head final : le commit qui contient ce rapport.
- Aucune fusion, tag, release ni publication.

## Fonctionnalités réelles

`trim_start(str)`, `trim_end(str)`, `find(str, substring)`, `repeat(str, n)`.
Les fonctions existantes sont conservées ; aucun alias `to_upper`/`to_lower`,
aucune regex. Zéro dépendance externe, aucun `unsafe`, Rust stable.

- `trim_start`/`trim_end` : même définition d'espace Unicode que `trim`
  (propriété White_Space, y compris U+00A0 et U+2003), tabulations et sauts
  de ligne compris.
- `find` : index base 0 en **points de code Unicode**, `none` si absent,
  `0` pour la sous-chaîne vide. Aucune normalisation Unicode implicite. Pire
  cas O(n·m) documenté.
- `repeat` : `n` entier ; `repeat(str,0)=""`, `n<0` = `E_RANGE`, chaîne vide
  immédiate quel que soit `n`, dimension `checked_mul` et budget mémoire
  vérifiés **avant** allocation, `E_OVERFLOW`/`E_MEMORY`, jamais d'allocation
  partielle. Conversion i64→usize vérifiée pour les cibles 32 bits.

## Scénarios S01–S03 (sorties réelles)

```
>trim_start("  ab ")                                  => "ab "
>trim_end("  ab ")                                    => "  ab"
>len(trim_start("")), len(trim_end(""))                => 0 0
s="  x  "; >trim_start(s)=="x  ", trim_end(s)=="  x", trim(s)=="x" => true true true
>len(trim_start("\t\n x")), len(trim_end("x \t\n"))    => 1 1
>len(trim_start("   ")), len(trim_end("   "))          => 0 0
>find("héllo","l")                                    => 2
>find("abc","z")                                      => none
>find("abc","")                                       => 0
>find("a😀b😀","😀")                                   => 1
>find("éx","x")                                => 2
>find("é","e")                                        => none
>find("😀a","a")                                      => 1
>repeat("ab",3)                                       => ababab
>len(repeat("ab",0))                                  => 0
>len(repeat("",9223372036854775807))                   => 0
repeat("ab",-1)                                       => E_RANGE (1)
repeat("ab","x")                                      => E_TYPE (1)
repeat("ab",9223372036854775807)                       => E_OVERFLOW ou E_MEMORY (1)
limite mémoire 1 Kio : repeat("ab",1000000)            => E_MEMORY (1)
```

Cas complémentaires testés : espaces Unicode littéraux (U+00A0, U+2003),
chaîne vide, tout-espaces, cohérence avec `trim`, accents combinés,
occurrences multiples, emoji, caractères multi-octets, types incorrects,
`repeat("", -1)` = `E_RANGE`, budget mémoire avant allocation.

## expand et check

- `expand` annonce les complexités réelles : `find` en O(n·m) pire cas
  documenté, `repeat` en O(taille produite) temps et mémoire avec contrôle
  avant allocation, `trim_*` en O(n).
- `check` connaît les noms et arités via les métadonnées natives ; une
  fonction utilisateur qui masque `find`/`repeat` ne produit pas de faux
  `E_ARITY` (leçon B1-R01), vérifié par test.

## Tests

- `cargo test --workspace` : **231/231**.
- `cargo test --workspace --release` : **231/231**.
- Détail ARM64 : 72 CLI, 83 core, 14 capacités, 16 JSON, 42 sémantique,
  4 chaînes.
- Les 224 tests précédents sont conservés ; 7 nouveaux, aucun supprimé,
  ignoré ni affaibli.

## Qualification x86-64

Sous `qemu-x86_64` (cible musl) : 83 core, 14 capacités, 16 JSON,
42 sémantique, 4 chaînes, soit **159 tests x86-64** sans échec. ARMv7
explicitement non qualifié.

## Binaire ARM64

- Taille : `1 393 544` octets.
- Dépendances : `libc`, `libm`, `libgcc_s` ; aucune crate externe, aucun
  `unsafe`.
- SHA-256 : `42375d175511a0b4edd8490417439985933bd98477b6bbd5a5fc3e0aa95810f6`.

## Limites restantes

- `find` : pire cas O(n·m) documenté (algorithme de recherche standard de la
  bibliothèque Rust).
- `repeat` : pas de garantie anti-OOM absolue ; une taille valide mais
  gigantesque peut échouer en `E_MEMORY` via `try_reserve`, sans allocation
  partielle.
- Modèle mémoire embarqué approximatif (hints explicites).
- Bionic natif et ARMv7 non qualifiés ; B3–B5 non engagés.
- Audits indépendants Muse et ChatGPT requis sur ce commit ; porte
  Go/No-Go de Rom avant B3 et avant fusion.

## B2-bis — réserves d'audit

Corrections strictement correctives du 2026-12-23.

- Base vérifiée : head `809a329268c56a463177a10bcaf1b9903fe7a485`.
- SHA du commit de correction : `af877e11fc823dc6c3dd4891b1c8db06174ff1d7`.
- Head final : le commit qui contient cette mise à jour du rapport.

### B2-R01 — fuel et échéance

Les quatre primitives participent au budget coopératif :

- `trim_start`/`trim_end` parcourent la chaîne par blocs avec checkpoint ;
- `find` effectue elle-même la recherche, avec checkpoint tous les 256
  octets ;
- `repeat` vérifie le budget pendant la boucle de copie ;
- `repeat("", n)` reste immédiat.

Tests dédiés : `E_FUEL` et `E_DEADLINE`, non récupérables par `??`, sur
chaîne longue pour chaque primitive.

### B2-R02 — mémoire

Les chaînes produites par `trim_start`/`trim_end` sont comptabilisées
auprès de l'instance **avant** leur allocation (`check_memory_hint`) :
dépassement = `E_MEMORY` structuré, non récupérable. `repeat` vérifiait
déjà dimension et budget ; le modèle reste approximatif, sans promesse
anti-OOM absolue, sans réécriture générale.

### B2-R03 — documentation

- `expand` n'annonce plus de « O(n) moyenne » pour `find` : seule la borne
  O(n·m) pire cas documentée est affichée.
- Complexités synchronisées : `trim_*` O(n) scan + O(k) allocation du
  résultat ; `repeat` O(taille produite) temps et mémoire ; `find` sans
  matérialisation.
- Scénarios S01f et S02e de la matrice remplacés par les véritables
  chaînes Unicode testées (U+00A0, U+2003, accent combiné U+0301), plus
  aucun substitut textuel.

### Validation finale (sorties réelles)

```
cargo fmt --all -- --check        → exit 0
cargo clippy --workspace --all-targets -- -D warnings → propre
cargo test --workspace           → 233/233
cargo test --workspace --release → 233/233
cargo build --release            → OK
```

Détail ARM64 : 72 CLI, 83 core, 14 capacités, 16 JSON, 42 sémantique,
6 chaînes. Les 231 tests précédents sont conservés ; 2 nouveaux, aucun
supprimé, ignoré ni affaibli.

### Qualification x86-64

Sous `qemu-x86_64` (musl) : 83 core, 14 capacités, 16 JSON, 42 sémantique,
6 chaînes, soit **161 tests x86-64** sans échec. ARMv7 explicitement non
qualifié.

### Binaire ARM64

- Taille : `1 393 272` octets.
- Dépendances : `libc`, `libm`, `libgcc_s` ; aucune crate externe, aucun
  `unsafe`.
- SHA-256 : `e553f36d37544a86b86e3966224df4edbbdf57513169ad2a3f0efe77b9f94e26`.

### Limites restantes

Inchangées : `find` O(n·m) pire cas, `repeat` sans garantie anti-OOM
absolue (échec structuré via `try_reserve`), mémoire approximative, Bionic
natif et ARMv7 non qualifiés, B3–B5 non engagés. Audits indépendants Muse
et ChatGPT requis sur ce commit ; fusion et B3 après validation de Rom.

## B2-ter — cadence des contrôles coopératifs (résidu B2-R01)

Correction strictement corrective du 2026-12-23.

- Base vérifiée : head `c7a598e790524383275daa673f51b76e75c8a4a3`.
- SHA du commit de correction : `e2637c5c2c6f09174b82a94e853a488ea220ecbf`.
- Head final : le commit qui contient cette mise à jour du rapport.

Le travail coopératif est désormais compté en unités réelles, indépendantes
de la largeur UTF-8 : caractères parcourus/copiés pour `trim_start` et
`trim_end`, positions comparées pour `find`, octets répétés pour `repeat`.
La copie du résultat de `trim_*` participe au budget par blocs, et plus
seulement le parcours.

Preuves de non-régression :

- même nombre de ticks pour une chaîne ASCII et une chaîne Unicode de même
  nombre de caractères (parcours, copie et recherche) ;
- fuel borné sur chaînes Unicode multi-octets pour les quatre primitives ;
- échéance expirant **pendant** le traitement d'une valeur déjà construite
  (et non seulement à l'entrée) pour les quatre primitives ;
- `repeat("", n)` reste immédiat ;
- `E_FUEL`/`E_DEADLINE` jamais récupérés par `??`.

### Validation finale (sorties réelles)

```
cargo fmt --all -- --check        → exit 0
cargo clippy --workspace --all-targets -- -D warnings → propre
cargo test --workspace           → 236/236
cargo test --workspace --release → 236/236
cargo build --release            → OK
```

Détail ARM64 : 72 CLI, 83 core, 14 capacités, 16 JSON, 42 sémantique,
9 chaînes. Les 233 tests précédents sont conservés ; 3 nouveaux, aucun
supprimé, ignoré ni affaibli.

### Qualification x86-64

Sous `qemu-x86_64` (musl) : 83 core, 14 capacités, 16 JSON, 42 sémantique,
9 chaînes, soit **164 tests x86-64** sans échec. ARMv7 explicitement non
qualifié.

### Binaire ARM64

- Taille : `1 393 304` octets.
- Dépendances : `libc`, `libm`, `libgcc_s` ; aucune crate externe, aucun
  `unsafe`.
- SHA-256 : `28b543de237d5c328eb375740ad6bab35cbdca85880e2391129fce7bc067c3f4`.

### Limites restantes

Inchangées : `find` O(n·m) pire cas, `repeat` sans garantie anti-OOM
absolue (échec structuré via `try_reserve`), mémoire approximative, Bionic
natif et ARMv7 non qualifiés, B3–B5 non engagés. Audits indépendants Muse
et ChatGPT requis sur ce commit ; fusion et B3 après validation de Rom.

## B2-quater — granularité bornée des contrôles coopératifs

Correction strictement corrective du 2026-12-23.

- Base vérifiée : head `c7ff44590235c7959fcf3c876f2e69c1383d147f`.
- SHA du commit de correction : `89e35357db5142d3e155e79dbf80dea95da98d4f`.
- Head final : le commit qui contient cette mise à jour du rapport.

- `find` effectue elle-même la comparaison des sous-chaînes et **facture
  chaque comparaison d'octet** au budget : le pire cas O(n·m) documenté est
  réellement borné, pas seulement le nombre de positions examinées.
- `repeat` copie sur frontières de caractères par blocs d'au plus 256
  octets : une copie unique géante est bornée elle aussi, pas seulement le
  nombre de copies.
- `repeat("", n)` reste immédiat ; `E_FUEL`/`E_DEADLINE` jamais récupérés
  par `??`.

Tests dédiés : `find` à comparaisons coûteuses (1000 caractères communs
puis désaccord) sous fuel borné, `repeat` d'une seule grande copie sous
fuel borné, avec et sans `??`.

### Validation finale (sorties réelles)

```
cargo fmt --all -- --check        → exit 0
cargo clippy --workspace --all-targets -- -D warnings → propre
cargo test --workspace           → 238/238
cargo test --workspace --release → 238/238
cargo build --release            → OK
```

Détail ARM64 : 72 CLI, 83 core, 14 capacités, 16 JSON, 42 sémantique,
11 chaînes. Les 236 tests précédents sont conservés ; 2 nouveaux, aucun
supprimé, ignoré ni affaibli.

### Qualification x86-64

Sous `qemu-x86_64` (musl) : 83 core, 14 capacités, 16 JSON, 42 sémantique,
11 chaînes, soit **166 tests x86-64** sans échec. ARMv7 explicitement non
qualifié.

### Binaire ARM64

- Taille : `1 393 408` octets.
- Dépendances : `libc`, `libm`, `libgcc_s` ; aucune crate externe, aucun
  `unsafe`.
- SHA-256 : `2d1f84d4a928da11121898670a6e9174ae80a51d4df60d2b069fa1c103f81454`.

### Limites restantes

Inchangées : `find` O(n·m) pire cas (désormais réellement facturé),
`repeat` sans garantie anti-OOM absolue, mémoire approximative, Bionic
natif et ARMv7 non qualifiés, B3–B5 non engagés. Audits indépendants Muse
et ChatGPT requis sur ce commit ; fusion et B3 après validation de Rom.
