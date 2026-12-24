# Audit tiers Iceman (OpenCode) — 2026-12-23, trié par Muse

Audit sur main (238 tests, avant B3), lecture seule, tests rejoués
sur Debian 13 aarch64, Rust 1.85.1 système et 1.99.1.

## Nouveau, réel
- MSRV non déclarée : is_multiple_of() (stabilisé après 1.85) casse
  le build sur Rust stable distro Debian 13 (1.85.1), 9 occurrences.
  Aucun rust-version dans les Cargo.toml, README dit « stable Rust
  toolchain ». À trancher : déclarer MSRV ou remplacer par % == 0
  pour compiler sur la distro de référence. Cohérent avec la
  philosophie sobriété/i7-860/Debian.
- Budget mémoire partiel sur chemins I/O hôte : read/list_dir/env,
  matérialisation des sorties run (plafond 1 Mio côté hôte non
  comptabilisé moteur) sans pré-comptabilisation avant allocation.
- join/replace allouent sans garde proportionnelle (repeat/split
  ont checkpoints/hints).

## Connu et documenté
- ExitStatusExt Unix-only dans le CLI (Windows hors périmètre v1,
  Linux/Android d'abord).
- write non atomique documenté ; sandboxing par capacité, pas par
  chemin, documenté ; UTF-8 strict, pas de binaire, documenté.
- README 224 tests vs 238 : retard de statut, corrigé aux fusions.

## Confirmé sain
Zéro unsafe, zéro dépendance, capacités centralisées et
intersection manifeste, run sans shell, check capacités, overflow/
divzero structurés, exemples README conformes.

Rien lancé : réserve, décision de Rom (MSRV surtout) avant v0.1.

Cadrage (ChatGPT, 2026-12-23) : lot transversal de consolidation
après B5, avant v0.1 — MSRV privilégier 1.85.1 Debian 13, déclarée
dans les manifestes et qualifiée par tests réels ; plateformes
supportées/testées/non qualifiées distinguées, Windows non annoncé
sans preuve ; budgets anciennes primitives (E/S hôte, join,
replace, sorties matérialisées) ; README/garanties/limites.
Écriture atomique, confinement par chemins, flux binaires =
évolutions distinctes, validation de Rom. Priorité : B3-R01, B3,
B4, B5.
