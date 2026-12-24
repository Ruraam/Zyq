PHASE 2B — B3-quinquies, dernier résidu B3-R01, validé par Rom le
2026-12-23. Périmètre strictement limité aux nouvelles primitives
B3 et leurs chemins internes ; aucun durcissement général des
anciennes primitives, aucune optimisation, aucune nouvelle
fonctionnalité, aucune fusion, aucun démarrage de B4 sans
validation de Rom.

Base : branche feat/phase2b-b3-collections, head audité des deux
côtés a085383b83c8e98078830f73bc940dad6d5e0575 (262/262). Les 262
tests sont préservés intégralement. Rust stable, zéro dépendance,
aucun unsafe.

Résidu : les copies préalables via list_snapshot restent intégrales
avant les checkpoints ; dans flatten, les contrôles comptabilisent
le travail parcouru indépendamment des éléments produits (une
sous-liste immense copiée d'un bloc est facturée à granularité
bornée). Gestion commune des copies de collections soumise aux
budgets, limitée au périmètre B3 ; allocations temporaires
comptabilisées, dimensions et budget vérifiés avant allocation,
tampons libérés non comptabilisés artificiellement, aucune promesse
anti-OOM absolue.

Critères de clôture figés par Rom : tous parcours/copies/snapshots
B3 aux budgets coopératifs, granularité maximale documentée ; tests
sur collections préconstruites (parcours, copies, vides, sous-listes
vides), E_FUEL/E_DEADLINE/E_MEMORY non récupérables par ??,
libération après succès, erreur et abandon ; relecture de
l'ensemble des chemins B3-R01, pas seulement du dernier diff ; cinq
commandes Cargo debug et release, fmt et Clippy strict, rapport
précis des garanties et limites, qualification ARM64 et x86-64,
ARMv7 explicitement non qualifié, audits indépendants Muse et
ChatGPT, validation explicite de Rom. Une fois ces critères
satisfaits, B3-R01 est clôturé ; aucune exigence hors périmètre ne
retarde la fusion.
