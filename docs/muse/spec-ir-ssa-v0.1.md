# ZYQ — spécification IR SSA v0.1 (conception, 2026-12-24)

Compatible architecture self-hosting consolidée. Aucun code,
interfaces v0.1 et D1–D6 gelés, aucune fonctionnalité source
ajoutée pour l'IR.

## Modèle
Modules, fonctions signées, types alignés sur la sémantique gelée
(int float bool str list dict range seq stream none), blocs de
base, valeurs SSA à identifiants déterministes, paramètres de bloc
plutôt que phi implicite.

## Instructions
Arithmétique/logique vectorisée explicite, comparaisons,
conversions, accès collections, appels, contrôle, runtime
(arène, capacités, budgets). Chaque instruction déclare effets et
capacité requise.

## Contrôle de flux
Branches conditionnelles, sauts, retours, terminateurs uniques
par bloc, graphe validé (dominance, accessibilité).

## Effets et sécurité
Capacités explicites propagées et vérifiées, budgets
mémoire/fuel/temps visibles, erreurs structurées et sorties
différées au contrat gelé.

## Sérialisation
Format versionné, ordre canonique, identifiants déterministes,
normalisation, reproductibilité bit à bit.

## Validation
Vérificateur indépendant, invariants obligatoires, conformité,
différentiels oracle Rust, ARM64/x86-64 sans hypothèse d'archi.

## Décisions ouvertes
Représentation des fermetures, des flux paresseux en IR, granularité
des checkpoints budgets. Implémentation sur GO distinct.
