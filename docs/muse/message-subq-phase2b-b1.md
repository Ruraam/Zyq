PHASE 2B — B1 JSON natif ZYQ, validé par Rom le 2026-12-23.
Premier sous-lot seulement ; B2–B5 sur validations distinctes.

Base : main e7b9b7faf3a7e950806243b78645133b3662dd39 (spécification
2B consolidée docs/specification-2b-en.md, corpus docs/corpus-2b.md,
matrice docs/test-matrix-2b.md cas J01–J09 et T01–T03). Branche
dédiée feat/phase2b-b1-json. Les 204 tests existants sont conservés
intégralement, aucun supprimé, ignoré ni affaibli. Aucune fusion,
tag, release ni publication sans validation de Rom. Rust stable,
zéro dépendance externe, aucun unsafe, aucune optimisation
prématurée, aucune modification des autres projets Ruraam.

Périmètre B1 : from_json(str), to_json(value), to_json_pretty(value),
conformément à la spécification 2B B1 : RFC 8259, null ↔ none, ordre
d'insertion, i64 exact au-delà de 2^53, hors i64 erreur explicite,
clés dupliquées refusées, clés non textuelles/cycles/NaN/infinis
refusés sans conversion ni null silencieux, pretty 2 espaces,
aller-retour, limites profondeur/mémoire/fuel/échéance respectées
dans les parcours internes.

Réserves d'audit à intégrer : E_JSON distingue explicitement erreurs
de lecture récupérables par ?? et erreurs de sérialisation non
récupérables, les deux comportements testés avec ?? ; complexité de
détection des doublons traitée par index temporaire ou documentée
réellement dans expand, sans réécriture générale des dictionnaires ;
cas J01–J09 transformés en tests exécutables précis.

Critères : cinq commandes Cargo debug et release, fmt et Clippy
strict, documentation EN/FR synchronisée si écart, rapport avec SHA,
sorties réelles, taille et SHA-256 du binaire, limites restantes ;
qualification ARM64 et x86-64, ARMv7 explicitement non qualifié ;
audits indépendants Muse et ChatGPT sur le commit final ; porte
Go/No-Go de Rom avant B2 et avant fusion.

R01 (avant B1, critère d'acceptation) : E_JSON lecture récupérable
par ?? (JSON invalide, clé dupliquée, nombre hors limites) ;
E_JSON sérialisation non récupérable (clé non textuelle, cycle,
NaN/infini) ; E_TYPE/E_MEMORY/E_DEPTH/E_FUEL/E_DEADLINE non
récupérables ; ne jamais convertir une erreur de ressources en
E_JSON. Tests obligatoires : from_json("bad") ?? "fallback" rend
fallback code 0 ; to_json({1:"x"}) ?? "fallback" donne E_JSON code 1
sans afficher le fallback ; last_error() conserve le diagnostic
opérationnel ; fallback non évalué quand inutile ; code, position,
récupérabilité et cohérence texte/JSON vérifiés par catégorie.
R03 : cas J01–J09 scindés en scénarios exécutables précis (id,
programme complet, mode, fixtures/capacités, stdout exact,
diagnostic/position, code de sortie, propriétés) avant le code.
