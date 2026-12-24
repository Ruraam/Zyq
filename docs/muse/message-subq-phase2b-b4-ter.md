PHASE 2B — B4-ter, dernier résidu B4-R02, validé par Rom le
2026-12-23. Correction strictement locale : aucun changement des
règles lexicales, aucune réouverture des fonctionnalités validées,
aucun durcissement transversal anticipé, aucune fusion, aucun
démarrage de B5 sans validation de Rom.

Base : branche feat/phase2b-b4-files-paths, head audité des deux
côtés fef5633e5f49a6dd73adf425066fa8fa74318bc0 (276/276). Les 276
tests sont préservés intégralement. Rust stable, zéro dépendance,
aucun unsafe.

Résidu : dans join_path, les boucles de validation des composants,
de calcul des dimensions et de construction du chemin participent
toutes au budget coopératif, indépendamment du nombre de caractères
produits ; composants vides comptabilisés. Tests ciblés sur listes
de composants vides préconstruites, fuel/échéance/mémoire non
récupérables par ??.

Critères : cinq commandes Cargo debug et release, fmt et Clippy
strict, rapport actualisé, qualification ARM64 et x86-64, ARMv7
explicitement non qualifié, audits indépendants Muse et ChatGPT sur
le commit final, fusion et B5 après validation explicite de Rom.
