PHASE 2B — B1-ter, correction minimale de diagnostic JSON, validée
par Rom le 2026-12-23. Aucun nouveau chantier, aucune fusion, aucun
démarrage de B2 sans validation de Rom.

Base : branche feat/phase2b-b1-json, head audité des deux côtés
078fd57138a667af298ee0a9d994f8fc960b0213 (223/223). Les 223 tests
sont préservés intégralement.

Défaut confirmé par Muse : from_json("[1 2]") donne E_JSON à
l'octet 4 alors que le séparateur fautif est à l'octet 3 (base 0) —
le séparateur inattendu est consommé avant la construction du
diagnostic. Corriger la position pour les séparateurs de tableaux
et d'objets, les deux-points et les échappements invalides, avec
tests de non-régression sur les offsets exacts.

Critères : cinq commandes Cargo debug et release, fmt et Clippy
strict, rapport actualisé, audits indépendants Muse et ChatGPT sur
le commit final, fusion et B2 après validation explicite de Rom.
