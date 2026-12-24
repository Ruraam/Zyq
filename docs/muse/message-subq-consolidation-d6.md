CONSOLIDATION D6 — MAINTENANCE ZYQ, validé par Rom le 2026-12-23.
Dernier sous-lot de la consolidation D1–D6, bloquante avant v0.1.

Base : main après fusion D5 (PR #15, merge b932897 ; vérifier le
head réel au départ). Branche dédiée feat/consolidation-d6-
maintenance. Les 311 tests existants sont conservés intégralement.
Aucune fusion, tag, release ni publication sans validation de Rom.
Rust stable 1.85.1 MSRV, zéro dépendance externe, aucun unsafe,
aucune modification des autres projets Ruraam.

Périmètre D6 : découpage d'interp.rs sans changement de
comportement, documentation, inventaire des doublons avant
suppression d'archives. Reliquats D4-bis : set_deadline_after ne
doit pas effacer une deadline existante, échéance run calculée
avant spawn, test script .zyq mordant, demi-phrase spec EN/FR
budget REPL par saisie.

Critères : commandes nommées avec exit codes sur 1.85.1 et stable,
fmt et Clippy strict, documentation EN/FR synchronisée, rapport
avec SHA et limites, qualification ARM64/x86-64, audit indépendant
Muse poussé, fusion après validation explicite de Rom.
