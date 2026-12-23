# ZYQ phase 1, lot 1-bis — corrections et qualification

Statut : corrections qualifiées sur `feat/phase1-lot1-interpreter`, sans
fusion, tag, release, publication de crate ni lot 2.

- SHA initial (audité) : `c712c9f1263d554f7b41fb6d6445e8f5f3bc1896`
- SHA du commit de corrections : `877056a88772261a13362f41b8e067164009c3a9`
- Head final : le commit qui contient ce rapport (voir `git log` sur la
  branche). Aucun rebase, aucun amend du commit audité.

## Corrections

### BUG-01 — faux dépassement entier

Cause : conversion prématurée de l'exposant `i64` en `u32`. La puissance
entière traite maintenant exactement les bases `0`, `1` et `-1` quel que
soit l'exposant, conserve `0^0=1` et les exposants négatifs (résultat
flottant, `0^-1` = `E_DIVZERO`), et ne rend `E_OVERFLOW` que pour un vrai
dépassement (`2^64`, `2^4294967296`, `(-2)^64`).

Sorties réelles (release) :

```
zyq -e '>1^4294967296, 0^4294967296, (-1)^4294967297'          => 1 0 -1
zyq -e '>1^9223372036854775807, 0^9223372036854775807, (-1)^9223372036854775807'
                                                               => 1 0 -1
zyq -e '>2^4294967296'                                          => E_OVERFLOW (1)
```

Tests : limites `u32` (4294967295/4294967296/4294967297), `i64::MAX`,
`(-2)^63`, `(-2)^64`, `0^-1`, en debug et release.

### BUG-02 — littéraux flottants non finis

`1e999` n'est plus un littéral valide : le lexer rend `E_LITERAL` avec la
position exacte du littéral. Les infinis issus d'opérations flottantes
restent permis. `float()` et `num()` refusent désormais une chaîne dont la
conversion n'est pas finie (`E_CONVERT`) ; `int()` refuse déjà NaN, infini
et hors intervalle.

```
zyq -e '1e999'      => E_LITERAL, --> 1:1, code 2
zyq -e '>1e999'     => E_LITERAL, --> 1:2, code 2
zyq -e '>float("1e999")' => E_CONVERT (1)
zyq -e '>num("1e999")'   => E_CONVERT (1)
zyq -e '>int(1e300)'     => E_CONVERT (1)
zyq -e '>int(1e18), float(3), num("42"), num("4.5")' => 1000000000000000000 3.0 42 4.5
```

### BUG-03 — indexation négative officielle

- `list`, `range`, `str` : `-1` = dernier élément, O(1) pour listes et
  plages, y compris aux extrêmes `i64` (une plage complète a 2^64 éléments).
- Indice hors collection, collection vide, `i64::MIN`, `i64::MAX` :
  `E_INDEX`, sans dépassement intermédiaire (calcul en `i128`/`u128`).
- Affectation par indice négatif : `a[-1]=9` valide, hors bornes
  `E_INDEX`.
- `seq` paresseuse : indice négatif = `E_INDEX` explicite, jamais de
  matérialisation silencieuse ; indice positif ne tire qu'au plus `i+1`
  éléments.
- Tranches : bornes non négatives en v1, `E_RANGE` sinon ; bornes positives
  hors collection ramenées à l'intervalle valide. Toute sémantique de
  tranche supplémentaire devra être spécifiée avant extension.
- Spécifications EN et FR synchronisées dans le même commit.

```
zyq -e '>[1,2,3][-1], [1,2,3][-2], [1,2,3][-3]'  => 3 2 1
zyq -e '>(1..10)[-1], (10..2..-2)[-1]'           => 10 2
zyq -e '>[1,2,3][-4]'                             => E_INDEX (1)
zyq -e '>[1,2,3][0..-1]'                          => E_RANGE (1)
```

### ARCH-01 — registre de l'arène

Le coût O(nombre d'emplacements) de `register` est documenté dans
`arena.rs`, avec la piste liste libre / emplacements générationnels à
jeton `Drop`. Aucune optimisation prématurée. Les garanties sont testées :
compteur d'allocations monotone, temporaires récupérés par `Rc`, réemploi
des emplacements morts, destruction déterministe des cycles au teardown.

### TEST-01 — profondeur de récursion

- Profondeur d'appel configurable par instance
  (`Engine::set_max_call_depth`, défaut prudent 64).
- La CLI exécute l'interpréteur sur un fil dédié de 32 Mio avec une limite
  de 256 : la garde ne dépend plus de la pile du processus.
- Tests : récursion directe, mutuelle et fonctions imbriquées ;
  processus réduit à `ulimit -s 1024` ; pile de test de 1 Mio avec limite 8 ;
  expression profondément imbriquée sous pile réduite. Erreurs structurées
  `E_DEPTH`/`E_SYNTAX`, jamais de débordement.

Limite restante documentée honnêtement : la garde est fondée sur la
profondeur, pas sur l'espace de pile restant. En debug, une centaine
d'appels consomme plusieurs Mio (frames non optimisées) ; un hôte embarqué
sur une petite pile doit abaisser `set_max_call_depth` (par exemple 16 pour
1 Mio). La CLI fournit 32 Mio et 256. Durcissement définitif prévu au lot 4.

## Compléments de qualification

Tests ajoutés (22 nouveaux cas, 96 au total) :

- très grands exposants (bases 0/1/-1, `u32`, `i64::MAX`) et vrais
  dépassements ;
- comparaisons exactes int/float au-delà de 2^53, dont `i64::MAX` face à
  `2^63` flottant et `i64::MIN` face à `-2^63` ;
- plages aux bornes `i64` (longueur 2^64, indexation négative O(1),
  `first`/`last`, `len` en `E_OVERFLOW`, pas descendant aux extrêmes) ;
- réitération de séquences avec effets de bord, captures lues au moment de
  l'itération, erreurs différées observables au tirage ;
- copies de collections cycliques (liste et dictionnaire, autoréférence
  directe vers la copie, cycles indirects vers l'original) ;
- diagnostics Unicode : colonne en points de code (`x="éé"; >y` → 1:10) ;
- cohérence debug/release : même suite exécutée dans les deux profils ;
- conversions `usize` auditées : `take`/`drop` bornent au lieu de tronquer
  silencieusement sur cible 32 bits (`usize::try_from`), indexation comparée
  en `u128` ; tests avec des comptes `i64::MAX` ;
- expressions combinant pipes et arithmétique (S01–S11, A01, V18).

## Validation finale (sorties réelles)

```
cargo fmt --all -- --check
(exit 0, aucune sortie)

cargo clippy --workspace --all-targets -- -D warnings
    Checking zyq-core v0.1.0
    Checking zyq-std v0.1.0
    Checking zyq-cli v0.1.0
    Finished `dev` profile [unoptimized + debuginfo] target(s)

cargo test --workspace
  zyq-cli  tests/cli.rs        19 passed
  zyq-core unittests           41 passed
  zyq-std  tests/semantics.rs  36 passed

cargo test --workspace --release
  zyq-cli  tests/cli.rs        19 passed
  zyq-core unittests           41 passed
  zyq-std  tests/semantics.rs  36 passed

cargo build --release
    Finished `release` profile [optimized] target(s)
```

Les 46 cas normatifs du lot 1 restent couverts et verts ; aucun des 74 tests
antérieurs n'a été supprimé ni affaibli.

## Binaire

Cible de ce rapport : `aarch64-unknown-linux-gnu` (Debian 13 proot,
ARM64).

- Taille : `1053384` octets (environ 1,0 Mio), non strippé.
- Dépendances dynamiques : `libc.so.6`, `libm.so.6`, `libgcc_s.so.1`
  (plus le chargeur ELF). `libfastpath.so` apparaît dans `ldd` du fait de
  l'environnement omalauncher/proot, pas de ZYQ.
- Aucune dépendance de crate externe : `Cargo.lock` ne liste que
  `zyq-core`, `zyq-std` et `zyq-cli`.
- SHA-256 : `be8cc8232fcacdef95bedbe7f13eaa418304425884b4c688078926fcf57224d6`

## Limites et anomalies restantes

- Garde de profondeur fondée sur un budget d'appels, pas sur la pile
  restante (voir TEST-01).
- Profondeur syntaxique bornée à 128 (`E_SYNTAX`).
- Arène : parcours linéaire documenté (ARCH-01), réemploi O(n) au pire.
- Aucun matériel 32 bits ARMv7 exécuté ici : les troncatures `usize` ont été
  auditées et corrigées par `try_from`/comparaisons `u128`, mais la cible
  elle-même reste non testée.
- Hors lot 1-bis : flux et capacités (lot 2), dictionnaires complets,
  `expand`/`check`/REPL/`run` (lot 3), API embarquable publique et
  durcissement mémoire (lot 4).

## BUG-04 — parité des exposants négatifs extrêmes

Correction ciblée du 2026-12-23, dans la continuité du lot 1-bis.

- SHA du commit de correction : `92aee9c9a8abb5226e5d729b7a1b09644b8f59a2`
- Base vérifiée : head `ef182b2d75bfe8cf8ecb0171f6a9589cd6e11ce9`.

Cause : `(base as f64).powf(exponent as f64)` perd la parité de l'exposant
au-delà de 2^53. `int_pow` et le nouveau chemin `float ^ int` conservent
d'abord la parité exacte (`exponent % 2`) et n'utilisent le flottant que
pour la magnitude. Le signe du zéro après sous-dépassement suit la parité
exacte. Les cas `0`, `1`, `-1`, `0^0`, les exposants négatifs et `i64::MIN`
sont traités sans conversion risquée ni dépassement.

Sorties réelles (release) :

```
zyq -e '>(-1)^-9007199254740993, (-1)^-9223372036854775807, (-2)^-9007199254740993, (-2.0)^-9007199254740993, (-1)^-9223372036854775808'
  => -1.0 -1.0 -0.0 -0.0 1.0
zyq -e '>0^-9223372036854775808'
  => E_DIVZERO: zero cannot be raised to a negative power (code 1)
```

Frontières couvertes : `2^53-1`, `2^53`, `2^53+1`, `i64::MIN`, `i64::MAX`,
exposants négatifs pairs et impairs extrêmes, bases entières et flottantes
négatives, mélanges float/int.

Validation finale : `cargo fmt --all -- --check` (exit 0),
`cargo clippy --workspace --all-targets -- -D warnings` (propre),
`cargo test --workspace` et `--release` : **100/100** dans chaque profil
(20 CLI, 44 core, 36 std ; 4 nouveaux tests), `cargo build --release` OK.

Binaire release : 1 053 384 octets, même jeu de dépendances dynamiques
(libc, libm, libgcc_s), SHA-256
`fb4381fc417e39241db942cf3bc928177d8c4e5d8b05678eec24d00aa5719681`.

Limites restantes : inchangées (garde de profondeur fondée sur le budget
d'appels, profondeur syntaxique 128, complexité O(n) documentée de l'arène,
cible 32 bits ARMv7 non exécutée ici). Aucune nouvelle limite introduite.
