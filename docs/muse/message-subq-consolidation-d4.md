CONSOLIDATION D4 — CLI ET PROCESSUS ZYQ, validé par Rom le
2026-12-23. Quatrième sous-lot de la consolidation D1–D6, bloquante
avant v0.1. D5–D6 sur autorisations distinctes.

Base : main après fusion D3 (PR #13, merge 223e4c5 ; vérifier le
head réel au départ). Branche dédiée feat/consolidation-d4-cli.
Les 305 tests existants sont conservés intégralement. Aucune
fusion, tag, release ni publication sans validation de Rom. Rust
stable, zéro dépendance externe, aucun unsafe, aucune optimisation
prématurée, aucune modification des autres projets Ruraam.

Périmètre D4 : options CLI fuel, mémoire et échéance (validation
stricte, valeurs invalides = erreur d'usage explicite, jamais de
repli silencieux), timeout de run avec libération des ressources,
limites des processus descendants documentées honnêtement,
comportement SIGINT et pipe fermé préservés. Interfaces choisies
listées dans le rapport pour validation de Rom.

Critères : cinq commandes Cargo debug et release, fmt et Clippy
strict, documentation EN/FR synchronisée, rapport avec SHA, sorties
réelles, taille et SHA-256 du binaire, limites restantes ;
qualification ARM64 et x86-64, ARMv7 explicitement non qualifié ;
audit indépendant Muse poussé ; fusion après validation explicite
de Rom.
