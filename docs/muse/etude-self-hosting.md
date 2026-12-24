# ZYQ — étude self-hosting (conception uniquement, 2026-12-23)

Aucun code, aucune branche, interfaces v0.1 gelées, contrats D1–D6
inchangés. Décisions structurantes à arbitrer par Rom.

## Architecture cible
Lexer, parser, analyse sémantique, IR propre, optimiseur,
générateur de code, diagnostics — tous écrits en ZYQ, en
réutilisant la sémantique gelée (capacités, budgets, erreurs
structurées). L'interpréteur Rust actuel reste la référence
d'oracle pendant tout le bootstrap.

## Bootstrap par étapes
1. Compilateur ZYQ-en-ZYQ interprété par le Rust actuel
   (génération 0 : produit un artefact, pas encore natif).
2. Backend natif minimal ARM64/x86-64 : génération 1 compilée
   par l'interpréteur, vérifiée contre l'oracle.
3. Génération 2 : le compilateur natif compile sa propre source ;
   reproductibilité bit à bit entre générations exigée.
4. Retrait de Rust de la chaîne finale seulement après preuve.

## Backend — comparaison
- Natif propre : indépendance maximale, coût élevé, aligné
  philosophie Ruraam, aucun dépendance externe.
- LLVM : rapide à obtenir, dépendance lourde contraire à la
  sobriété, acceptable seulement comme temporaire.
- IR intermédiaire indépendant : portabilité, étape intermédiaire
  recommandée avant natif direct.

## Indépendance — définitions
Compilateur écrit en ZYQ ≠ absence de dépendances. Distinguer :
compilation du compilateur, runtime, bibliothèque standard,
outils, distribution. Chaque niveau se conquiert séparément.

## Portabilité préservée
PRoot ARM64, UML ARM64, Linux x86-64, musl statique, MSRV et
reproductibilité de la chaîne actuelle intacts pendant la
transition.

## Risques
Performance de l'interprété en génération 0, taille du backend
natif, dérive sémantique entre oracle et compilateur, coût de
maintenance double pendant le bootstrap.

## Critères de validation
Reproductibilité entre générations, 311 tests conservés comme
oracle, qualification PRoot/UML à chaque génération, aucune
régression de contrat.

## Roadmap indicative
Après stabilisation v0.1 : porte 0 architecture arbitrée,
génération 0 interprété, IR, backend natif minimal, génération 2
auto-compilée, retrait Rust.
