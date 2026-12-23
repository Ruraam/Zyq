# ZYQ phase 2, consolidation D5 — portabilité et distribution

Statut : D5 implémenté et qualifié sur
`feat/consolidation-d5-portability`. D6 n'est pas engagé.

- Base vérifiée : `main` = `c4c965f69cac2c6264a0ec16ff891dcaf6ca36ac`
  (fusion D4, PR #14).
- SHA du commit d'implémentation :
  `ca8ea98940e3ffdd5de656370a8585ff7cc9d15e`.
- Head final : le commit qui contient ce rapport.
- Aucune fusion, tag, release ni publication.

## MSRV

- `rust-version = "1.85.1"` dans `[workspace.package]`, hérité par les
  trois crates (`rust-version.workspace = true`).
- Édition 2021 et profil release inchangés.
- `is_multiple_of` : **21 occurrences réelles** remplacées par
  `% N == 0` (le mandat en annonçait 23 ; le compte réel du dépôt est 21).
- Deux écarts Clippy propres à 1.85 corrigés : un `#[allow]` documenté
  (faux positif `only_used_in_recursion` sur `seen`, lu/push/pop réellement)
  et une boucle de test réécrite (`format_collect`).
- Rustfmt 1.85.1 pris comme référence (`cargo +1.85.1 fmt --check` = 0),
  et 1.99.1 passe aussi.

## Commandes nommées et codes de sortie (les deux toolchains)

Exécutées par `./ci.sh` (sortie réelle, `ci_exit=0`) :

```
### toolchain 1.85.1
cargo +1.85.1 fmt --all -- --check                     exit=0
cargo +1.85.1 clippy --workspace --all-targets -- -D warnings exit=0
cargo +1.85.1 test --workspace                        exit=0
cargo +1.85.1 test --workspace --release              exit=0
cargo +1.85.1 build --release                         exit=0
### toolchain 1.99.1
cargo +1.99.1 fmt --all -- --check                     exit=0
cargo +1.99.1 clippy --workspace --all-targets -- -D warnings exit=0
cargo +1.99.1 test --workspace                        exit=0
cargo +1.99.1 test --workspace --release              exit=0
cargo +1.99.1 build --release                         exit=0
```

Les suites rendent 311/311 dans les deux toolchains et les deux profils.

## Qualification par plateforme

| Environnement | ABI | Exécution | Résultat |
|---|---|---|---|
| Debian 13 ARM64 sous PRoot/omalauncher (appareil Android) | `aarch64-unknown-linux-gnu` | native (pas QEMU) | 311 tests |
| ARM64 statique musl | `aarch64-unknown-linux-musl` | native | 311 tests |
| x86-64 statique musl | `x86_64-unknown-linux-musl` | sous QEMU 10.0.13 (pas natif) | 216 tests core/std |
| Android Bionic natif | `aarch64-linux-android` | non exécuté | **non qualifié** |
| ARMv7 | `armv7-*` | non exécuté | **explicitement non qualifié** |
| Windows | `*-windows-*` | non exécuté | **non annoncé** |

La suite CLI complète ne tourne pas sous QEMU x86-64 : elle relance le
binaire sans binfmt enregistré. Les 216 tests x86-64 sont ceux qui
s'exécutent en processus.

## Distribution musl

Binaires release construits et inspectés :

```
aarch64-musl : ELF 64-bit ARM aarch64, statically linked
               ldd → not a dynamic executable
               taille 1 594 088 octets
               SHA-256 78371315c30e80983617127708485ec2ffa2f267cb723b46f6791aaadb41dd9a
x86_64-musl  : ELF 64-bit x86-64, static-pie linked
               ldd → not a dynamic executable
               taille 1 667 632 octets
               SHA-256 c57f53dcc85f3737720988a5ba60d681ebf0873d585ccfcd61985f764d4e12d4
```

Le binaire ARM64 musl est exécuté nativement (`2+3*4` → 14) et la suite
complète y tourne. Le binaire x86-64 musl est exécuté sous QEMU (`14`).
Une liaison statique de libc **ne supprime pas libc** : elle l'incorpore.

## Reproductibilité

Deux builds propres dans des répertoires cibles séparés produisent le même
binaire que le build de référence :

```
6be8c6f9b1066dfe1dd8c6a670cd77e40de4c30b655c7f143bcaa02b82107aa7  /tmp/zyq-repro-a/release/zyq
6be8c6f9b1066dfe1dd8c6a670cd77e40de4c30b655c7f143bcaa02b82107aa7  /tmp/zyq-repro-b/release/zyq
6be8c6f9b1066dfe1dd8c6a670cd77e40de4c30b655c7f143bcaa02b82107aa7  target/release/zyq
```

Reproductibilité prouvée par comparaison d'octets (`cmp` identique).

## Binaire de référence ARM64 (glibc)

- Taille : `1 473 032` octets.
- SHA-256 : `6be8c6f9b1066dfe1dd8c6a670cd77e40de4c30b655c7f143bcaa02b82107aa7`.
- Dépendances : libc, libm, libgcc_s ; aucune crate externe, aucun
  `unsafe`.

## Licence

`LICENSE` MIT à la racine, titulaire **Ruraam Technologies**.

## CI

- `.github/workflows/ci.yml` ajouté : `actions/checkout` officielle,
  installation directe des toolchains par rustup, aucune action tierce.
- **GitHub Actions n'a pas été exécuté dans cet environnement** : je ne
  prétends aucun run distant vert.
- `ci.sh` local, sans compte, exécuté : `ci_exit=0` sur les deux
  toolchains.

## Tests

311 tests, identiques à la base : les changements D5 sont de portabilité et
n'ajoutent aucun test. Aucun test supprimé, ignoré ni affaibli.

## Limites restantes

- Bionic natif Android, ARMv7 et Windows non qualifiés.
- x86-64 exécuté sous QEMU uniquement (aucun matériel x86-64 disponible).
- MSRV prouvée sur ARM64 Linux ; la cible x86-64 n'est vérifiée qu'en
  émulation.
- Un `#[allow]` Clippy documenté pour un faux positif de 1.85.
- Pas de release ni de publication : les binaires musl ne sont pas
  distribués dans ce lot.
- D6 non engagé ; audit indépendant Muse requis ; fusion après validation
  explicite de Rom.
