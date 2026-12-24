PHASE 2B — B2-quater, strictement correctif, validé par Rom le
2026-12-23. Aucune nouvelle fonctionnalité, aucune optimisation,
aucun changement de syntaxe, sémantique ou périmètre, aucune fusion,
aucun démarrage de B3 sans validation de Rom.

Base : branche feat/phase2b-b2-strings, head audité des deux côtés
c7ff44590235c7959fcf3c876f2e69c1383d147f (236/236). Les 236 tests
sont préservés intégralement.

Dernière réserve B2-R01 — granularité bornée des contrôles
coopératifs : find comptabilise intégralement le travail interne de
comparaison des sous-chaînes, pas seulement les positions examinées
(pire cas O(n·m) au budget) ; repeat borne la taille de chaque copie
entre contrôles, pas seulement le nombre de copies. Tests de
non-régression dédiés (fuel sur find à comparaisons coûteuses, fuel
sur repeat à grande chaîne unique), E_FUEL/E_DEADLINE non
récupérables par ??, repeat("",n) immédiat préservé.

Critères : cinq commandes Cargo debug et release, fmt et Clippy
strict, rapport actualisé, qualification ARM64 et x86-64, ARMv7
explicitement non qualifié, audits indépendants Muse et ChatGPT sur
le commit final, fusion et B3 après validation explicite de Rom.
