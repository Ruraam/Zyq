PHASE 2B — B1-bis JSON, strictement correctif, validé par Rom le
2026-12-23. Aucune nouvelle fonctionnalité, aucune optimisation,
aucune fusion, aucun démarrage de B2 sans validation de Rom.

Base : branche feat/phase2b-b1-json, head audité des deux côtés
fb33cd679f7e81c96f91dd6646cbc3c34c654e44 (220/220 debug et release).
Les 220 tests existants sont préservés intégralement, aucun supprimé,
ignoré ni affaibli. Rust stable, zéro dépendance externe, aucun
unsafe.

B1-R01 — check et masquage : le contrôle statique d'arité doit
respecter la résolution des portées et le masquage des primitives
natives par les fonctions utilisateur. Reproduit par Muse :
from_json(a,b)=a+b; >from_json(1,2) exécute 3 mais check donne
E_ARITY. Tester fonctions redéfinies, paramètres portant le nom
d'une primitive, liaisons locales. Critère : aucun faux E_ARITY sur
programme valide, détection conservée pour les vraies primitives.

B1-R02 — profondeur JSON : harmoniser définition et conditions
limites entre from_json, to_json et to_json_pretty. Critère :
aller-retour possible à la profondeur maximale autorisée, E_DEPTH
au-delà, jamais converti en E_JSON.

B1-R03 — limites de ressources : compléter les tests de
sérialisation fuel, échéance, mémoire approximative. Critère :
diagnostics de ressources propagés, non récupérables, conformes au
modèle embarqué existant.

B1-R04 — corpus/matrice : les scénarios J01 et J03 de la matrice
(docs/test-matrix-2b.md lignes du tableau) ont réintroduit des
accolades JSON non échappées ; corriger les exemples documentaires
pour les rendre strictement identiques aux programmes testés
(\{ obligatoire, interpolation).

Critères : tests de non-régression dédiés, documentation EN/FR
synchronisée, cinq commandes Cargo debug et release, fmt et Clippy
strict, rapport actualisé avec SHA et limites, qualification ARM64
et x86-64, ARMv7 explicitement non qualifié, audits indépendants
Muse et ChatGPT sur le commit final, fusion et B2 après validation
explicite de Rom.
