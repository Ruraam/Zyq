PHASE 2B — B5-bis mathématiques, strictement correctif, validé par
Rom le 2026-12-23. Aucun élargissement du périmètre, aucune fusion,
aucune publication, consolidation D1–D6 sur autorisation distincte.

Base : branche feat/phase2b-b5-math, head audité des deux côtés
e9ee78ee04b9f19551b9e15876c06585206995f1 (288/288). Les 288 tests
sont préservés intégralement. Rust stable, zéro dépendance, aucun
unsafe.

B5-R01 — compteur de mean : absence de débordement silencieux
garantie, compteur élargi ou arithmétique vérifiée.
B5-R02 — sémantique IEEE : accumulation séquentielle gauche→droite
normative dans les specs EN/FR, y compris accumulation finie
produisant un infini avant un infini de signe opposé (→ NaN).
B5-R03 — corpus : M03j corrigé, first sur flux épuisé produit
E_EMPTY et non none ; matrice alignée sur le test count(stdin) ;
échéance pendant le calcul de mean vérifiée par test.

Critères : cinq commandes Cargo debug et release, fmt et Clippy
strict, rapport actualisé, qualification ARM64 et x86-64, ARMv7
explicitement non qualifié, audits indépendants Muse et ChatGPT sur
le commit final, fusion après validation explicite de Rom.
