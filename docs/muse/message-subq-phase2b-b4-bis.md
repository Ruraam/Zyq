PHASE 2B — B4-bis fichiers et chemins, strictement correctif,
validé par Rom le 2026-12-23. Aucune réouverture des opérations de
fichiers validées, aucun durcissement transversal anticipé, aucune
optimisation, aucune fusion, aucun démarrage de B5 sans validation
de Rom.

Base : branche feat/phase2b-b4-files-paths, head audité des deux
côtés 07bf264c48bcf6330ba3a7cecd621872a44b169f (273/273). Les 273
tests sont préservés intégralement. Rust stable, zéro dépendance,
aucun unsafe.

B4-R01 — typage : join_path accepte exclusivement une liste de
chaînes, type vérifié avant tout parcours, aucun flux ni autre
itérable consommé implicitement.
B4-R02 — ressources : mécanismes de copie bornée de B2 réutilisés
pour basename et dirname ; parcours, validations, copies et
allocations internes de join_path couverts, composants vides
inclus ; tests sur valeurs préconstruites, fuel, échéance et
mémoire, non récupérables par ??.
B4-R03 — documentation : caractères Unicode et octets comptabilisés
distingués ; complexités en fonction du nombre de composants et de
leur longueur totale ; règles lexicales Unix synchronisées dans
specs EN/FR, corpus, matrice et expand. Extension de l'interface
Rust Host documentée pour les utilisateurs embarqués.

Critères : cinq commandes Cargo debug et release, fmt et Clippy
strict, rapport actualisé, qualification ARM64 et x86-64, ARMv7
explicitement non qualifié, audits indépendants Muse et ChatGPT sur
le commit final, fusion et B5 après validation explicite de Rom.
