CONSOLIDATION D3 — RESSOURCES ZYQ, validé par Rom le 2026-12-23.
Troisième sous-lot de la consolidation D1–D6, bloquante avant
v0.1. D4–D6 sur autorisations distinctes.

Base : main après fusion D2 (PR #12, merge e09071f ; vérifier le
head réel au départ). Branche dédiée
feat/consolidation-d3-resources. Les 302 tests existants sont
conservés intégralement. Aucune fusion, tag, release ni publication
sans validation de Rom. Rust stable, zéro dépendance externe, aucun
unsafe, aucune optimisation prématurée, aucune modification des
autres projets Ruraam.

Périmètre D3 : comptabilisation cumulative des allocations
temporaires simultanées, matérialisations, anciennes primitives
(notamment E/S hôte read/list_dir/env, join, replace, sorties
matérialisées de run), longueur maximale des lignes de flux.
Budgets coopératifs fuel/échéance/mémoire sur le travail interne,
granularité bornée documentée, erreurs non récupérables par ??.
Aucune promesse anti-OOM absolue : modèle approximatif honnête,
garanties et limites documentées EN/FR.

Critères : cinq commandes Cargo debug et release, fmt et Clippy
strict, documentation EN/FR synchronisée, rapport avec SHA, sorties
réelles, taille et SHA-256 du binaire, limites restantes ;
qualification ARM64 et x86-64, ARMv7 explicitement non qualifié ;
audit indépendant Muse poussé ; fusion après validation explicite
de Rom.
