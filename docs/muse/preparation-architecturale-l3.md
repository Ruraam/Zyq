# Zyq L3 — préparation architecturale (GO cadrage, 2026-12-24)

Base feat/lot2-ssa a5dd288. Conception uniquement, lecture
seule, aucun code, pas de L4/L5.

## Chaîne
AST → typage/sémantique → SSA (lowering principal, L1/L2
préservés) → MIR (références/emprunts explicites) →
optimisations → backend natif. MIR intervient après SSA, ne la
remplace pas.

## Modèle MIR
Types/valeurs hérités SSA + Ref{cellule, provenance, LoanId}.
Blocs/terminaux comme SSA, paramètres de bloc. Instructions :
BorrowShared, BorrowExclusive, EndBorrow, Deref, ProjectRef,
Store, Move, Call/Return avec effets/capacités.
Ownership par cellule/arène, emprunts partagés multiples ou
exclusif unique, déplacements terminent l'emprunt source,
durées bornées EndBorrow.

## Vérification
Invariants : provenance unique, pas d'usage après EndBorrow,
compatibilité jonctions CFG (union, rejet ambigu), aliasing
contrôlé, diagnostics déterministes numérotés. Vérificateur
indépendant interprocédural à point fixe.

## Compatibilité
Transition progressive : SSA inchangée, MIR en couche ajoutée,
codec/version propres, L1/L2 non cassés. Décisions justifiées
par code actuel ou marquées nouvelles propositions.

## Livrable et acceptation
Architecture cible, structures, invariants formels, exemples
valides/invalides, stratégie tests négatifs/positifs avant code,
risques : fermetures échappées, alias, coût checkpoints.
Critères L3 : spécification formelle auditée, matrice exécutée
contre oracle, GO distinct de Rom. L3 non déclaré prêt.
