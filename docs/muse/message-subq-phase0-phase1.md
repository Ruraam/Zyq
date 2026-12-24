# Message SubQ — Phase 0 + Phase 1 ZYQ (2026-12-24)

SubQ, GO de Rom : Phase 0 + Phase 1 self-hosting ZYQ, audit et
matrice uniquement, aucun code, aucun L3.
Règle permanente : ZYQ doit être le langage de son propre
compilateur, à la fin zéro Rust. Rust = bootstrap temporaire et
oracle, jamais destination.
Phase 0 : réconcilier main v0.1 0883c4d (311 tests, D1-D6
gelées) et feat/lot2-ssa a5dd288 (L1/L2, 341 tests rapportés),
sans écraser contrats gelés. Classer chaque élément conservable,
adaptable, à réimplémenter en ZYQ. Inventaire exhaustif, état de
référence reproductible.
Phase 1 : matrice capacités nécessaires pour écrire le
compilateur en ZYQ — données, contrôle, fonctions, modules,
mémoire, types, erreurs, système. Chaque besoin = capacité
existante prouvée par test ou lacune planifiée. Aucune
fonctionnalité ajoutée par imitation Rust.
Livrable : rapport avec preuves, lacunes nommées, aucune
implémentation, aucun commit de code sans GO distinct.
Documents de référence sur docs/audits-muse : décision
self-hosting, feuille de route deux axes, audit/matrice Muse.
