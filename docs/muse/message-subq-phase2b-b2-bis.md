PHASE 2B — B2-bis chaînes, strictement correctif, validé par Rom le
2026-12-23. Aucune nouvelle fonctionnalité, aucune optimisation,
aucune fusion, aucun démarrage de B3 sans validation de Rom.

Base : branche feat/phase2b-b2-strings, head audité des deux côtés
809a329268c56a463177a10bcaf1b9903fe7a485 (231/231). Les 231 tests
sont préservés intégralement. Rust stable, zéro dépendance, aucun
unsafe.

B2-R01 — fuel et échéances : les parcours internes des quatre
primitives respectent le budget coopératif (modèle lot 4-ter),
contrôles pendant les parcours concernés, tests dédiés E_FUEL et
E_DEADLINE, non récupérables par ??, cas immédiats conservés
(repeat("",n)).

B2-R02 — mémoire : comptabilisation des chaînes produites,
notamment trim_start/trim_end, vérification du budget avant
allocation, E_MEMORY structuré, modèle approximatif existant, aucune
réécriture générale, aucune promesse anti-OOM absolue.

B2-R03 — documentation : retirer l'affirmation O(n) en moyenne de
find dans expand si non justifiée, complexités synchronisées avec
l'implémentation réelle, substituts textuels Unicode des scénarios
S01f et S02e remplacés par les véritables chaînes testées.

Critères : tests de non-régression dédiés, cinq commandes Cargo
debug et release, fmt et Clippy strict, documentation EN/FR et
matrice synchronisées, rapport actualisé, qualification ARM64 et
x86-64, ARMv7 explicitement non qualifié, audits indépendants Muse
et ChatGPT sur le commit final, fusion et B3 après validation
explicite de Rom.
