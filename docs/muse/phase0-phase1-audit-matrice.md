# ZYQ Phase 0 + Phase 1 — audit et matrice (2026-12-24)

GO de Rom le 2026-12-24. Conception/documentation, aucun code.

## Phase 0 — réconciliation
Base v0.1 main 0883c4d, 311 tests, D1-D6 gelées. L1/L2 sur
feat/lot2-ssa a5dd288, 341 tests rapportés, SSA modèle/codec/
vérificateur/lowering. À réconcilier sans écraser contrats gelés.
Classement : conservable = spécifications, tests, sémantique,
contrats D1-D6 ; adaptable = structures SSA, codec JSON ;
à réimplémenter en ZYQ = lexer, parser, typage, SSA, MIR,
vérificateur, backend, diagnostics.

## Phase 1 — matrice capacités
Données structures/énumérations/tableaux/chaînes : dictionnaires
et listes existent, énumérations à vérifier. Contrôle conditions
boucles appels récursion : existent. Fonctions paramètres
retours internes : fermetures par référence existent. Modules
imports visibilité : lacune identifiée, hors périmètre v0.1.
Mémoire allocation durée de vie : arène, à formaliser. Types
statique inférence composés : typage strict, inférence SSA L2.
Erreurs diagnostics propagation : structurés, ?? limité.
Système fichiers sorties binaire : capacités fs, génération
binaire lacune backend.
Chaque besoin compilateur = capacité existante ou planifiée,
aucune fonctionnalité ajoutée par imitation Rust.
