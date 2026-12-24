PHASE 2B — B2 chaînes de caractères ZYQ, validé par Rom le
2026-12-23. Deuxième sous-lot seulement ; B3–B5 sur validations
distinctes.

Base : main après fusion B1 (PR #6, merge 2fda427, README 6b29aa7 ;
vérifier le head réel au départ). Branche dédiée
feat/phase2b-b2-strings. Les 224 tests existants sont conservés
intégralement, aucun supprimé, ignoré ni affaibli. Aucune fusion,
tag, release ni publication sans validation de Rom. Rust stable,
zéro dépendance externe, aucun unsafe, aucune optimisation
prématurée, aucune modification des autres projets Ruraam.

Périmètre B2, conformément à docs/specification-2b-en.md B2 :
trim_start(str), trim_end(str) (même définition d'espaces que trim),
find(str, substring) index base 0 en points de code Unicode, none si
absent, sous-chaîne vide → 0 ; repeat(str, n) n entier, 0 → "",
négatif → E_RANGE, dimensions et budget mémoire vérifiés avant
allocation, dépassement E_OVERFLOW/E_MEMORY. Fonctions existantes
conservées, pas d'alias to_upper/to_lower, pas de regex.

R03 : cas S01–S03 de la matrice scindés en scénarios exécutables
précis avant le code. Limites fuel/échéance/mémoire respectées dans
les parcours internes ; expand annonce les complexités réelles
(find pire cas O(n·m) documenté) ; check connaît noms et arités,
masquage par fonctions utilisateur respecté (leçon B1-R01).

Critères : cinq commandes Cargo debug et release, fmt et Clippy
strict, documentation EN/FR synchronisée si écart, rapport avec SHA,
sorties réelles, taille et SHA-256 du binaire, limites restantes ;
qualification ARM64 et x86-64, ARMv7 explicitement non qualifié ;
audits indépendants Muse et ChatGPT sur le commit final ; porte
Go/No-Go de Rom avant B3 et avant fusion.

Compléments d'acceptation (ChatGPT, sans élargissement) : trim_start/
trim_end testés sur espaces Unicode, tabulations, vide, tout-espaces,
caractères reconnus identiques à trim ; find testé multioctets,
emojis, accents combinés, occurrences multiples, absentes, index en
points de code jamais octets ni graphèmes, aucune normalisation
Unicode implicite ; repeat testé vide, zéro, négatif, types
incorrects, dimensions avant allocation, conversions i64→usize sur
32 bits, repeat("",n) immédiat sans parcours ; expand annonce
O(taille produite) et coût mémoire de repeat ; non-régression des
224 tests et masquage des nouvelles primitives testés.
