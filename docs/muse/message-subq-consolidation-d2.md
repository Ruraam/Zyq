CONSOLIDATION D2 — ROBUSTESSE SYNTAXIQUE ZYQ, validé par Rom le
2026-12-23. Deuxième sous-lot de la consolidation D1–D6, bloquante
avant v0.1. D3–D6 sur autorisations distinctes.

Base : main après fusion D1 (PR #11, merge 0540b8a ; vérifier le
head réel au départ). Branche dédiée
feat/consolidation-d2-parser-depth. Les 299 tests existants sont
conservés intégralement. Aucune fusion, tag, release ni publication
sans validation de Rom. Rust stable, zéro dépendance externe, aucun
unsafe, aucune optimisation prématurée, aucune modification des
autres projets Ruraam.

Périmètre D2 : borner toutes les profondeurs du parseur et de l'AST
(parenthèses, listes, dictionnaires, appels, opérateurs unaires,
blocs, interpolations), avec diagnostic structuré localisé plutôt
qu'un arrêt brutal ou un débordement de pile. Aucune entrée, même
adversariale, ne doit produire de code 134 ni de panic. Limite
documentée EN/FR, cohérente avec MAX_VALUE_DEPTH et la profondeur
d'appel existantes. Tests sur entrées profondément imbriquées de
chaque construction, en CLI, REPL, check, expand et API embarquée.

Critères : cinq commandes Cargo debug et release, fmt et Clippy
strict, documentation EN/FR synchronisée, rapport avec SHA, sorties
réelles, taille et SHA-256 du binaire, limites restantes ;
qualification ARM64 et x86-64, ARMv7 explicitement non qualifié ;
audit indépendant Muse poussé (ChatGPT temporairement
indisponible) ; fusion après validation explicite de Rom.
