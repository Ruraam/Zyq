# ZYQ phase 2, consolidation D3 — ressources

Statut : D3 implémenté et qualifié sur
`feat/consolidation-d3-resources`. D4–D6 ne sont pas engagés.

- Base vérifiée : `main` = `e09071fdcf5d5fc9cd452ca176d39f8da89b3707`
  (fusion D2, PR #12).
- SHA du commit d'implémentation :
  `afe422a091260b27f2673271fb994ae84608653c`.
- Head final : le commit qui contient ce rapport.
- Aucune fusion, tag, release ni publication.

## Modèle de ressources

`TemporaryGuard` (RAII) : les tampons natifs temporaires sont réservés de
façon **cumulative** (les matérialisations imbriquées s'additionnent) et
libérés à l'abandon du guard. Les contrôles mémoire comparent la mémoire
d'arène vivante **plus** les temporaires vivants **plus** l'éventuel hint
courant. Modèle approximatif, aucune garantie anti-OOM absolue.

Granularité des checkpoints : 256 unités de travail (octets copiés,
éléments parcourus), documentée dans le code et la spec.

## Primitives couvertes

- `collect` (base de `list`, `sort`, `unique`, `join`, `run`, etc.) :
  réserve la capacité du vecteur au fil de la croissance.
- `join` : réserve les chaînes intermédiaires **et** la chaîne jointe
  simultanément, puis compte le résultat final.
- `read` : compte la chaîne lue avant exposition.
- `list_dir` : compte les noms et leur capacité avant création de la liste.
- `env` : compte la valeur d'environnement avant exposition.
- `run` : compte les sorties matérialisées (`out` + `err`) avant le dict.
- `replace` : compte les occurrences avec un parcours budgété, calcule la
  taille exacte du résultat avec arithmétique vérifiée, contrôle le budget
  avant l'allocation.
- Lignes de flux : **maximum 8 Mio par ligne**, lecture incrémentale bornée
  (le buffer ne dépasse jamais la limite). Dépassement = `E_IO` structuré.

## Tests

- `cargo test --workspace` : **305/305**.
- `cargo test --workspace --release` : **305/305**.
- Détail ARM64 : 89 CLI, 94 core, 27 capacités, 13 collections, 16 JSON,
  7 math, 48 sémantique, 11 chaînes.
- Les 302 tests précédents sont conservés ; 3 nouveaux, aucun supprimé,
  ignoré ni affaibli.

Nouveaux tests : réservation cumulative de deux guards simultanés puis
libération ; `read`/`join`/`replace` sous plafond mémoire ; ligne de flux
de 8 Mio + 1 octet rejetée en `E_IO`.

## Validation finale (sorties réelles)

```
cargo fmt --all -- --check        → exit 0
cargo clippy --workspace --all-targets -- -D warnings → propre
cargo test --workspace           → 305/305
cargo test --workspace --release → 305/305
cargo build --release            → OK
```

## Qualification x86-64

Sous `qemu-x86_64` (cible musl) : 94 core, 27 capacités, 13 collections,
16 JSON, 7 math, 48 sémantique, 11 chaînes, soit **216 tests x86-64** sans
échec. ARMv7 explicitement non qualifié.

## Binaire ARM64

- Taille : `1 471 776` octets.
- Dépendances : `libc`, `libm`, `libgcc_s` ; aucune crate externe, aucun
  `unsafe`.
- SHA-256 : `d13bace5ef1d2f1b4561a52b5bba6d49b3e20adb9f69b047ad811d8410bf3b77`.

## Limites restantes

- Comptabilisation approximative : les chaînes ne sont comptées qu'aux
  points où un hint explicite existe ; pas de garantie anti-OOM absolue.
- Les opérations d'hôte (E/S, `run`) restent du code de confiance non
  préempté par le budget coopératif.
- Longueur maximale de ligne fixe (8 Mio), non configurable par programme.
- Bionic natif et ARMv7 non qualifiés.
- D4–D6 non engagés (CLI/processus, portabilité/MSRV, maintenance), sur
  autorisation distincte.
- Audit indépendant Muse requis ; fusion après validation explicite de
  Rom.
