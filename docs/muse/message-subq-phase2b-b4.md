PHASE 2B — B4 fichiers et chemins ZYQ, validé par Rom le
2026-12-23. Quatrième sous-lot seulement ; B5 sur validation
distincte, consolidation D1–D6 après B5 avant v0.1.

Base : main après fusion B3 (PR #8, merge 2a9b50d, README 1ebc985
préservé ; vérifier le head réel au départ). Branche dédiée
feat/phase2b-b4-files-paths. Les 263 tests existants sont conservés
intégralement, aucun supprimé, ignoré ni affaibli. Aucune fusion,
tag, release ni publication sans validation de Rom. Rust stable,
zéro dépendance externe, aucun unsafe, aucune optimisation
prématurée, aucune modification des autres projets Ruraam.

Périmètre B4, conformément à docs/specification-2b-en.md B4 :
append_file(path, text) création si absent, capacité fs.write, non
atomique documenté ; exists/is_file/is_dir capacité fs.read, absent
→ false, absence vs erreur opérationnelle vs E_CAPABILITY
distinguées ; basename/dirname/join_path(parts) purement lexicales,
aucune capacité ni accès au système de fichiers, liste de chaînes,
cas absolus/vides/relatifs au corpus, règles de plateforme
documentées. Pas de suppression, renommage, permissions ni écriture
récursive.

R03 : cas F01–F04 de la matrice scindés en scénarios exécutables
précis avant le code, fixtures hermétiques (aucun chemin système
supposé). Budgets coopératifs et mémoire dès la première
implémentation, tests fuel/échéance/mémoire inclus, non
récupérables par ?? ; expand annonce les complexités réelles ;
check connaît noms et arités, masquage et capacités respectés.

Critères : cinq commandes Cargo debug et release, fmt et Clippy
strict, documentation EN/FR synchronisée si écart, rapport avec SHA,
sorties réelles, taille et SHA-256 du binaire, limites restantes ;
qualification ARM64 et x86-64, ARMv7 explicitement non qualifié ;
audits indépendants Muse et ChatGPT sur le commit final ; porte
Go/No-Go de Rom avant B5 et avant fusion.

Compléments d'acceptation (sans élargissement) : liens symboliques
valides et cassés, comportement de exists/is_file/is_dir fixé
explicitement ; absence réelle vs erreur opérationnelle vs refus de
capacité distingués, permission système refusée jamais silencieuse
en false ; chemins lexicaux ".", "..", séparateurs répétés, racine,
relatifs et vides précisés et testés, aucune résolution physique ni
normalisation implicite ni consultation du système de fichiers ;
append_file création si absent, contenu existant conservé, ajout
exact sans saut de ligne automatique, capacité contrôlée avant tout
effet de bord. Fixtures temporaires hermétiques, tests de masquage,
diagnostics localisés, EN/FR cohérentes. Budgets dès
l'implémentation via les mécanismes B3, sans anticiper D1–D6.
