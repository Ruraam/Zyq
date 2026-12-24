PHASE 2B — B3-ter collections, strictement résiduel, validé par Rom
le 2026-12-23. Ne pas rouvrir les fonctionnalités validées, aucune
optimisation, aucune fusion, aucun démarrage de B4 sans validation
de Rom.

Base : branche feat/phase2b-b3-collections, head audité des deux
côtés 3f81a910e12836569737fdaac9fd40ac7ed054fe (259/259). Les 259
tests sont préservés intégralement. Rust stable, zéro dépendance,
aucun unsafe.

B3-R01 : terminer la comptabilisation des parcours, copies et
allocations internes des collections matérialisées ; tampon
persistant de flatten sur flux intégré au calcul mémoire de
l'instance pendant toute sa durée de vie.
B3-R02 : toutes les boucles de copie du tri fusion participent aux
budgets coopératifs.
B3-R03 : i64::MAX reste un index valide d'enumerate ; E_OVERFLOW
uniquement quand un élément exige un index non représentable ;
l'épuisement du flux ne provoque aucun faux dépassement ;
séquences et flux harmonisés.
Documentation : matrice et expand synchronisés avec la
généralisation de zip (specs EN/FR et corpus déjà à jour).

Tests de non-régression ciblés, fuel/échéance/mémoire non
récupérables par ??.

Critères : cinq commandes Cargo debug et release, fmt et Clippy
strict, rapport actualisé, qualification ARM64 et x86-64, ARMv7
explicitement non qualifié, audits indépendants Muse et ChatGPT sur
le commit final, fusion et B4 après validation explicite de Rom.
