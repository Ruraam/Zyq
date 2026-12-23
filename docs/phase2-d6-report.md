# ZYQ phase 2, consolidation D6 — maintenance

Statut : D6 implémenté et qualifié sur
`feat/consolidation-d6-maintenance`. Dernier sous-lot de la consolidation
D1–D6, bloquante avant v0.1. Aucune fusion, tag, release ni publication ;
fusion après validation explicite de Rom.

- Base vérifiée : `main` = `b93289773bfd3b367ab9c39b97c2f7e7f72a6e8b`
  (fusion D5, PR #15).
- SHA du commit d'implémentation :
  `50c9396a7f3dc786990c4743dbf34570487588f1`.
- Head final : le commit qui contient ce rapport.
- Les 311 tests existants sont conservés intégralement (même nombre,
  aucun supprimé, ignoré ni affaibli ; deux tests renforcés sur place,
  voir ci-dessous).
- Rust 1.85.1 MSRV inchangée, zéro dépendance externe ajoutée
  (`Cargo.toml`/`Cargo.lock` inchangés), aucun `unsafe`, aucun autre
  projet Ruraam modifié.

## Périmètre D6

### Découpage d'`interp.rs` (4 684 lignes → module `interp/`)

Extraction mécanique, sans changement de comportement : les blocs
`impl Engine` et les fonctions libres sont déplacés tels quels, les
méthodes privées partagées entre fichiers passent en `pub(crate)`
(visibilité interne au crate uniquement ; la surface publique est
inchangée, `interp::{type_error, runtime_error}` restent ré-exportés).

| Fichier | Lignes | Contenu |
|---|---|---|
| `interp/mod.rs` | 801 | types publics, `Engine`, configuration, `run`, budgets/ticks |
| `interp/exec.rs` | 555 | exécution des programmes/blocs/instructions, évaluation, appels |
| `interp/ops.rs` | 464 | unaire/binaire, comparaison, égalité structurelle |
| `interp/collections.rs` | 574 | appartenance, index, dictionnaires, matérialisation budgétée, tri |
| `interp/construct.rs` | 119 | allocations listes/dicts/seqs/streams |
| `interp/streams.rs` | 549 | itération et traction des flux paresseux |
| `interp/values.rs` | 171 | affichage et conversion hôte |
| `interp/helpers.rs` | 531 | environnements, plans de flux, erreurs, arithmétique |
| `interp/tests.rs` | 1040 | les 5 modules de tests d'origine, inchangés en nombre |

Notes de découpage : `Signal`/`Eval` passent en `pub(crate)` (ils sont le
type de retour des méthodes déplacées) ; le premier module de tests est
déplié dans `interp::tests` (chemins de tests d'origine conservés pour ce
groupe, préfixe `interp::tests::` ajouté aux quatre autres — cosmétique).

### Reliquats D4-bis

1. **`set_deadline_after` ne doit pas effacer une deadline existante.**
   Nouvelle sémantique (resserrante seulement) : un candidat calculé
   (`checked_add`) ne remplace l'échéance existante que s'il est plus
   précoce ; une durée non représentable laisse l'échéance existante
   intacte (jamais effacée, jamais de panic). `set_deadline` (absolue)
   reste le remplacement explicite. Le REPL réarme son budget par entrée
   via `set_deadline` absolue (`apply_repl_deadline` dans `main.rs`),
   puisque `set_deadline_after` ne desserre plus.
2. **Échéance `run` calculée avant spawn.** Dans `CliHost::run_process`,
   l'`Instant` d'échéance est calculé avant `Command::spawn` (le temps de
   lancement et de création des threads lecteurs est donc dans le budget
   `--run-timeout`) ; un timeout non représentable échoue avant tout
   spawn, sans enfant orphelin. `wait_with_timeout` reçoit l'échéance
   déjà calculée.
3. **Test script `.zyq` mordant.** `d4_bis_limits_apply_to_script_files`
   renforcé sur place : script `>count(1..1000000)` sous `--fuel 4`
   (`E_FUEL`, code 1) et `--deadline 1` (`E_DEADLINE`, code 1), avec le
   même script sans limite en contrôle fini (`1000000`, code 0). L'ancien
   script `>1+1` sous `--fuel 100` passait aussi sans application des
   limites aux fichiers.
4. **Demi-phrase spec EN/FR, budget REPL par saisie.** Ajoutée aux
   spécifications anglaise et française (§11) : `--fuel`/`--deadline`
   réappliqués avant chaque entrée du REPL (budget par entrée, pas par
   session), échéance `--run-timeout` calculée avant spawn, sémantique
   resserrante de `set_deadline_after`. Textes EN/FR synchronisés.

Le test historique `deadline_stops_an_infinite_program` est renforcé sur
place avec les scénarios du reliquat 1 (deadline expirée non prolongée ni
effacée par un `set_deadline_after` long ou non représentable, candidat
plus précoce resserrant) ; programmes finis, mordants sans risque de
boucle infinie en cas de régression.

### Documentation

- `docs/specification-en.md` / `docs/specification-fr.md` : phrases du
  reliquat 4, synchronisées EN/FR.
- `docs/architecture.md` : paragraphe sur le découpage du module `interp`.
- `README.md` : compteur de tests corrigé (299 → 311, reliquat relevé par
  l'audit D5).
- `docs/test-matrix.md` : lignes D6-01 à D6-04.
- `docs/archive-inventory.md` : **inventaire des doublons avant toute
  suppression d'archives** — 7 paires strictement identiques
  `docs/` ↔ `docs/history/` (mêmes SHA-256) et 2 paires divergentes à ne
  pas supprimer sans relecture. **Aucune suppression en D6** ; décision
  distincte de Rom requise.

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

Les suites rendent 311/311 dans les deux toolchains et les deux profils :
95 CLI, 94 core, 27 capacités, 13 collections, 16 JSON, 7 math,
48 sémantique, 11 chaînes.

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
s'exécutent en processus (94 core + 122 std), lancés un par un sous
`qemu-x86_64`, tous `exit=0`.

Précision d'environnement : les builds/tests musl sont ceux de Rust
1.99.1 (seule toolchain ayant les cibles musl installées ici) ; le build
x86-64 musl a requis `CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER=
x86_64-linux-gnu-gcc` (le `cc` hôte aarch64 rejette `-m64`). La MSRV
1.85.1 est prouvée sur ARM64 Linux gnu natif, comme en D5.

## Distribution musl et reproductibilité

```
aarch64-musl : ELF 64-bit ARM aarch64, statically linked
               ldd → not a dynamic executable
               taille 1 574 184 octets
               SHA-256 7f2e417437364e530251e07c41ca42235a98867238c45ce39c90bfbd9f5cd83e
x86_64-musl  : ELF 64-bit x86-64, static-pie linked
               ldd → not a dynamic executable
               taille 1 658 696 octets
               SHA-256 5ab1bac27c6be8dc72f61a7d6088044b41c243dc32d6358d3cbd3a364a743028
```

Les deux binaires exécutent `2+3*4` → `14` (ARM64 musl nativement,
x86-64 sous QEMU). Une liaison statique de libc **ne supprime pas libc** :
elle l'incorpore.

Binaire de référence ARM64 glibc (Rust 1.99.1) : 1 476 440 octets,
SHA-256 `d74cb161950a43a2a64029d52525f1c3cac82c7b044c7b0cbc2186e495ef1cb4`,
dépendances libc/libm/libgcc_s, aucune crate externe, aucun `unsafe`.
Deux builds propres dans des répertoires cibles séparés
(`/tmp/zyq-d6-repro-a`, `/tmp/zyq-d6-repro-b`) produisent des binaires
identiques octet pour octet (`cmp`) au build de référence.

## CI

- `.github/workflows/ci.yml` (ajouté en D5) est inchangé en D6.
- **GitHub Actions n'a pas été exécuté depuis cet environnement** : aucun
  run distant n'est revendiqué dans ce rapport (un run est déclenché par
  le push qui contient ce rapport).
- `ci.sh` local, sans compte, exécuté : `ci_exit=0` sur les deux
  toolchains.

## Limites restantes

- Bionic natif Android, ARMv7 et Windows non qualifiés.
- x86-64 exécuté sous QEMU uniquement (aucun matériel x86-64 disponible).
- MSRV 1.85.1 prouvée sur ARM64 Linux gnu ; distributions musl vérifiées
  sous 1.99.1 (voir précision ci-dessus).
- `apply_repl_deadline` : une durée non représentable sur le REPL laisse
  l'échéance courante intacte (cas limite ; les valeurs CLI en ms sont
  représentables sur la plateforme qualifiée).
- Aucune archive supprimée : l'inventaire des doublons attend une
  décision distincte de Rom (cf. `docs/archive-inventory.md`).
- Pas de tag, release ni publication : les binaires musl ne sont pas
  distribués dans ce lot. La consolidation D1–D6 est terminée côté
  implémentation ; v0.1 n'est pas publiée ici.
- Audit indépendant Muse requis ; fusion après validation explicite de
  Rom.
