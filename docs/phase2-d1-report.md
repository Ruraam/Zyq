# ZYQ phase 2, consolidation D1 — interface des capacités

Statut : D1 implémenté et qualifié sur
`feat/consolidation-d1-capabilities`. D2–D6 ne sont pas engagés.

- Base vérifiée : `main` = `4cc408b55575af1f7a1ce9f9b4116c90d8cb47ed`.
- SHA du commit d'implémentation :
  `8b98741d8c7e37280eba15cbcc09c1bc6638247d`.
- Head final : le commit qui contient ce rapport.
- Aucune fusion, tag, release ni publication.

## Interface réalisée

- `--allow <liste>` et `--deny <liste>` répétables, listes CSV
  (`fs.read,env`), capacités inconnues = erreur d'usage.
- `--allow-all` explicite.
- **Refus par défaut dans tous les modes** : sans option d'autorisation,
  aucune capacité n'est accordée (CLI, REPL, embarqué si l'hôte n'accorde
  rien).
- **`--deny` prioritaire absolu**, y compris sur `--allow` et `--allow-all`.
- **Manifeste = restriction uniquement** : il n'accorde jamais. Avec
  `--allow-all --manifest caps`, l'ensemble effectif est `caps` ; avec un
  manifeste seul, rien n'est accordé.
- `--manifest` explicite prioritaire sur le `<script>.manifest` adjacent ;
  une erreur de manifeste ne retombe jamais silencieusement sur l'autre.
- `--` sépare les options CLI des arguments du programme
  (`zyq --allow-all -e '>args()' -- --allow env` → `["--allow", "env"]`).
- La lecture du script et de son manifeste par la CLI est du **chargement de
  programme**, pas la capacité `fs.read` du programme
  (`--allow-all --deny fs.read script.zyq` s'exécute).

## Tests

- `cargo test --workspace` : **299/299**.
- `cargo test --workspace --release` : **299/299**.
- Détail ARM64 : 87 CLI, 91 core, 26 capacités, 13 collections, 16 JSON,
  7 math, 48 sémantique, 11 chaînes.
- Les 290 tests précédents sont conservés ; 9 nouveaux tests de politique
  (D1-01 à D1-09 dans la matrice), aucun supprimé, ignoré ni affaibli.
- Les appels de tests historiques qui supposaient l'ancien « accorde tout »
  passent désormais explicitement `--allow-all` via leurs helpers : les
  assertions sont inchangées, le contexte de capacité est explicite.

## Validation finale (sorties réelles)

```
cargo fmt --all -- --check        → exit 0
cargo clippy --workspace --all-targets -- -D warnings → propre
cargo test --workspace           → 299/299
cargo test --workspace --release → 299/299
cargo build --release            → OK
```

## Qualification x86-64

Sous `qemu-x86_64` (cible musl) : 91 core, 26 capacités, 13 collections,
16 JSON, 7 math, 48 sémantique, 11 chaînes, soit **212 tests x86-64** sans
échec. ARMv7 explicitement non qualifié.

## Binaire ARM64

- Taille : `1 469 600` octets.
- Dépendances : `libc`, `libm`, `libgcc_s` ; aucune crate externe, aucun
  `unsafe`.
- SHA-256 : `05d08d0d913d933f9d1127d5d856f4d9dd4d9de40fff05811811415e4c4d778c`.

## Limites restantes

- D2–D6 (robustesse du parseur, ressources, CLI/processus, portabilité/MSRV,
  maintenance) non engagés : consolidation bloquante avant v0.1, sur
  autorisation distincte.
- Un manifeste seul n'accorde rien : c'est une restriction, combinée à
  `--allow`/`--allow-all`.
- Les tests CLI complets restent ARM64 ; x86-64 couvre les suites en
  processus. Bionic natif et ARMv7 non qualifiés.
- Audits indépendants Muse et ChatGPT requis sur ce commit ; fusion après
  validation explicite de Rom.
