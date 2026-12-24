PHASE 2B — B2-ter, strictement correctif, validé par Rom le
2026-12-23. Aucune nouvelle fonctionnalité, aucune optimisation,
aucun changement de sémantique, aucune fusion, aucun démarrage de
B3 sans validation de Rom.

Base : branche feat/phase2b-b2-strings, head audité des deux côtés
c7a598e790524383275daa673f51b76e75c8a4a3 (233/233). Les 233 tests
sont préservés intégralement. B2-R02 et B2-R03 sont clôturées ; seul
le résidu B2-R01 est à finaliser.

Résidu B2-R01 — cadence des contrôles coopératifs : les checkpoints
présents doivent avoir une cadence indépendante de la représentation
UTF-8 et proportionnée au travail réellement réalisé, sur ASCII et
Unicode, couvrant parcours, comparaisons et copies internes des
quatre primitives. Tests de fuel sur chaînes Unicode multioctets ;
échéance qualifiée pendant un traitement, pas uniquement à
l'entrée ; opérations immédiates préservées (repeat("",n)) ;
E_FUEL/E_DEADLINE non récupérables par ??.

Critères : tests de non-régression dédiés, cinq commandes Cargo
debug et release, fmt et Clippy strict, rapport actualisé,
qualification ARM64 et x86-64, ARMv7 explicitement non qualifié,
audits indépendants Muse et ChatGPT sur le commit final, fusion et
B3 après validation explicite de Rom.
