# ZYQ phase 2, consolidation D4 — CLI et processus

Statut : D4 implémenté et qualifié sur `feat/consolidation-d4-cli`.
D5–D6 ne sont pas engagés.

- Base vérifiée : `main` = `223e4c50ede7f675a468bf08ba7a706b4b6f0bae`
  (fusion D3, PR #13).
- SHA du commit d'implémentation :
  `e13d43c3eef7ecaf44b4e1b63d9cce520649d1d9`.
- Head final : le commit qui contient ce rapport.
- Aucune fusion, tag, release ni publication.

## Interface réalisée

Options CLI (avant le programme, ou après `--` pour les arguments du
programme) :

```
--fuel <n>          budget de ticks (entier non signé, 0 accepté)
--memory <octets>   limite mémoire d'instance (entier non signé, 0 accepté)
--deadline <ms>     échéance en millisecondes (0 accepté = immédiate)
--run-timeout <ms>  délai maximal d'un processus lancé par run() (> 0)
```

Validation **stricte** : valeur absente, non numérique, négative ou
dépassant la cible = erreur d'usage explicite (sortie 2, JSON si `--json`),
jamais de repli silencieux. `--memory` doit tenir dans `usize` sur la cible.

Sémantique du timeout :

- `run()` tue et récupère (`wait`) l'enfant **direct** à expiration, puis les
  lecteurs stdout/stderr sont joints avant retour : descripteurs et tampons
  libérés.
- L'erreur est `E_TIMEOUT`, opérationnelle et récupérable par `??`.
- Les descendants ne sont pas signalés et peuvent garder des pipes ouverts :
  limite documentée honnêtement (aucune prétention de gestion de groupe de
  processus).
- `SIGINT` (130) et pipe fermé (sortie 0) inchangés, tests existants verts.

## Tests

- `cargo test --workspace` : **307/307**.
- `cargo test --workspace --release` : **307/307**.
- Détail ARM64 : 91 CLI, 94 core, 27 capacités, 13 collections, 16 JSON,
  7 math, 48 sémantique, 11 chaînes.
- Les 305 tests précédents sont conservés ; 2 nouveaux, aucun supprimé,
  ignoré ni affaibli.

Nouveaux tests :

- `d4_cli_limits_are_validated_and_applied` : `--fuel`,
  `--memory`, `--deadline` appliqués ; valeurs invalides (y compris JSON) =
  erreur d'usage.
- `d4_run_timeout_releases_resources` : timeout récupéré par `??`, erreur
  `E_TIMEOUT` non masquée, commande rapide intacte, 20 timeouts répétés sans
  fuite de descripteurs.

## Validation finale (sorties réelles)

```
cargo fmt --all -- --check        → exit 0
cargo clippy --workspace --all-targets -- -D warnings → propre
cargo test --workspace           → 307/307
cargo test --workspace --release → 307/307
cargo build --release            → OK
```

## Qualification x86-64

Sous `qemu-x86_64` (cible musl) : 94 core, 27 capacités, 13 collections,
16 JSON, 7 math, 48 sémantique, 11 chaînes, soit **216 tests x86-64** sans
échec. ARMv7 explicitement non qualifié.

## Binaire ARM64

- Taille : `1 472 640` octets.
- Dépendances : `libc`, `libm`, `libgcc_s` ; aucune crate externe, aucun
  `unsafe`.
- SHA-256 : `3a0909e6a5037028bfde7285a917dc386a8438dacb30f87d82b785b565d7abf9`.

## Limites restantes

- Timeout : seul l'enfant direct est tué ; les descendants peuvent
  survivre et retenir les pipes (documenté).
- Attente du timeout par sondage de 5 ms (granularité).
- Les opérations d'hôte restent du code de confiance non préempté.
- Bionic natif et ARMv7 non qualifiés.
- D5–D6 non engagés (portabilité/MSRV, maintenance), sur autorisation
  distincte.
- Audit indépendant Muse requis ; fusion après validation explicite de
  Rom.

## D4-bis — arbitrages de l'audit indépendant

Corrections du 2026-12-23 sur la base `2fe6481`.

- Base vérifiée : head `2fe64812077c1425566060af7e9964765423f568`.
- SHA du commit de correction : `53f41bd2dc6d533d3455a3ca91357afbd3befaea`.
- Head final : le commit qui contient cette mise à jour du rapport.

### A. run() et descendants

Sur timeout, l'enfant direct est tué et récupéré, mais les fils lecteurs
stdout/stderr ne sont **plus joints** : `run()` rend `E_TIMEOUT`
immédiatement même si un descendant garde les pipes ouverts. Les lecteurs
détachés se terminent quand le dernier détenteur des pipes les ferme. Test
dédié avec descendant maintenant les pipes : retour bien avant la durée du
descendant (au lieu d'attendre sa fin).

### B. REPL : budget par saisie

`--fuel` et `--deadline` sont réappliqués avant chaque entrée du REPL. Une
première commande coûteuse n'épuise plus le budget de la session. Tests :
deux `count(1..10)` sous `--fuel 20` produisent `10` et `10` ; après une
première entrée longue sous `--deadline 10`, `1+1` rend encore `2`.

### Mineurs

- Arithmétique `Instant` vérifiée (`checked_add`) dans `wait_with_timeout`
  et `set_deadline_after` ; durée non représentable = diagnostic ou aucune
  échéance installée, jamais de panic.
- `parse_u64` exige des chiffres ASCII stricts (`-1`, `+1`, `1_0`, ` 1`
  refusés), dépassement u64 = erreur d'usage explicite.
- Tests `--fuel 0`, `--deadline 0`, script `.zyq` avec limites.
- Matrice de tests complétée pour D2, D3 et D4.
- `--memory` reste un plafond **approximatif et non préemptif** : contrôlé
  aux frontières d'allocation, pas imposé par l'OS (documenté).

### Validation finale (sorties réelles)

```
cargo fmt --all -- --check        → exit 0
cargo clippy --workspace --all-targets -- -D warnings → propre
cargo test --workspace           → 311/311
cargo test --workspace --release → 311/311
cargo build --release            → OK
```

Détail ARM64 : 95 CLI, 94 core, 27 capacités, 13 collections, 16 JSON,
7 math, 48 sémantique, 11 chaînes. Les 307 tests précédents sont conservés ;
4 nouveaux, aucun supprimé, ignoré ni affaibli.

### Qualification x86-64

Sous `qemu-x86_64` (musl) : 216 tests sans échec. ARMv7 explicitement non
qualifié.

### Binaire ARM64

- Taille : `1 473 064` octets.
- Dépendances : `libc`, `libm`, `libgcc_s` ; aucune crate externe, aucun
  `unsafe`.
- SHA-256 : `23f90e1c2fd926cd6cfae6461ce1d1773b0cb2c148a5d1596511f28a00662551`.

### Limites restantes

- Sur timeout, les fils lecteurs détachés et les pipes restent ouverts tant
  qu'un descendant les détient : retour immédiat garanti, libération
  complète à la fin du descendant.
- Attente du timeout par sondage de 5 ms.
- `--memory` approximatif et non préemptif, sans garantie anti-OOM.
- Opérations d'hôte non préemptées ; Bionic natif et ARMv7 non qualifiés ;
  D5–D6 non engagés.
