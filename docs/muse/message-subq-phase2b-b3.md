PHASE 2B — B3 collections ZYQ, validé par Rom le 2026-12-23.
Troisième sous-lot seulement ; B4–B5 sur validations distinctes.

Base : main après fusion B2 (PR #7, merge 1894c79 ; vérifier le head réel au départ).
Branche dédiée feat/phase2b-b3-collections. Les 238 tests existants
sont conservés intégralement, aucun supprimé, ignoré ni affaibli.
Aucune fusion, tag, release ni publication sans validation de Rom.
Rust stable, zéro dépendance externe, aucun unsafe, aucune
optimisation prématurée, aucune modification des autres projets
Ruraam.

Périmètre B3, conformément à docs/specification-2b-en.md B3 :
sort_by(collection, key) stable, clé évaluée exactement une fois
par élément, entrée non mutée, matérialisant ; flatten(collection)
un niveau, sous-listes immédiates seulement, scalaires conservés,
aucune décomposition de chaînes ni consommation implicite des flux
imbriqués (handles partagés intacts), list → liste, range/seq →
seq paresseuse, stream → stream paresseux ; zip(a,b) E_LENGTH
immédiate si longueurs connues, différée sur flux avec consommation
d'un élément supplémentaire documentée, paresseux ;
enumerate(collection) base 0, paresseux ; find_first(collection,
predicate) arrêt immédiat, prédicat booléen strict, ambiguïté none
documentée.

R03 : cas C01–C07 de la matrice scindés en scénarios exécutables
précis avant le code. Budgets coopératifs et mémoire dès la première
implémentation (leçon B2 : parcours, comparaisons et copies internes
facturés à granularité bornée, tests fuel/échéance/mémoire inclus,
non récupérables par ??) ; expand annonce les complexités réelles ;
check connaît noms et arités, masquage respecté.

Critères : cinq commandes Cargo debug et release, fmt et Clippy
strict, documentation EN/FR synchronisée si écart, rapport avec SHA,
sorties réelles, taille et SHA-256 du binaire, limites restantes ;
qualification ARM64 et x86-64, ARMv7 explicitement non qualifié ;
audits indépendants Muse et ChatGPT sur le commit final ; porte
Go/No-Go de Rom avant B4 et avant fusion.

Compléments d'acceptation validés par Rom (sans élargissement) :
sort_by stabilité sur clés égales, évaluation unique prouvée par
compteur, propagation des erreurs, ressources pendant le tri ;
flatten listes cycliques, sous-listes vides, hétérogènes, alias de
flux imbriqués sans consommation ; zip longueurs différentes deux
sens, vides, erreurs différées, arrêt anticipé, fermeture des flux ;
enumerate indexation exacte, dépassement i64, aucune
matérialisation implicite ; find_first nombre exact d'appels du
prédicat, arrêt immédiat, comportement avec none. Primitives
paresseuses : propagation des erreurs différées, position des
sources aliasées conservée, libération des ressources. Budgets sur
le travail à chaque étape, pas seulement les éléments produits.
