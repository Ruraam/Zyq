# ZYQ — architecture self-hosting détaillée (conception, 2026-12-23)

Arbitrages Rom : tout en ZYQ, oracle Rust conservé, IR d'abord,
backend natif ensuite, LLVM transitoire seulement, indépendance
par couche dans l'ordre compilateur → runtime/stdlib → backend →
reproductibilité → outils/distribution. Aucun code, aucune
branche, interfaces v0.1 gelées, D1–D6 inchangés.

## Composants
Lexer, parser, analyse sémantique, IR, optimiseur, générateur,
diagnostics — modules ZYQ séparés, langage/IR/backends strictement
découplés. Diagnostics au format structuré existant.

## IR
Indépendante de l'architecture, typée, effets et capacités
explicites, budgets transportés, forme sérialisable pour
reproductibilité. Cibles ARM64 et x86-64 depuis la même IR.

## Backend natif
Sélection d'instructions, allocation de registres simple d'abord,
émission ELF, liaison musl statique. LLVM transitoire possible,
jamais structurel.

## Bootstrap
G0 interprété par Rust ; G1 natif comparé à l'oracle ; G2
auto-hébergé, reproductibilité bit à bit sur environnements
propres exigée avant chaque transition. 311 tests = oracle
permanent, qualification PRoot/UML à chaque génération.

## Indépendance par couche
Évaluée séparément, aucun retrait prématuré de l'oracle.

## Risques et mitigations
Performance G0 (budgets coopératifs), dérive sémantique (oracle +
tests), taille backend (minimal d'abord), double maintenance
(périmètre gelé).

## Décisions restant à arbitrer avant développement
1. Forme de l'IR : SSA ou non.
2. Runtime : GC, arène comme l'actuel, ou ownership.
3. Périmètre du premier backend natif.
4. Moment du retrait de l'oracle Rust.
