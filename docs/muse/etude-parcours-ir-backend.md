# ZYQ — étude parcours source → IR → vérificateur → backend

Conception et validation théorique, 2026-12-24. Aucun code,
interfaces v0.1 et D1–D6 gelés, dépôt inchangé.

## Parcours
Lexer/parser → analyse sémantique → construction IR SSA →
validation types/effets/capacités → graphe de contrôle →
préparation backend. Grammaire et sémantique source inchangées.

## Cas représentatifs
Arithmétique vectorisée (+/(1..100)^2), conditions/boucles,
fonctions/appels, collections, flux lines(), capacités et refus,
fuel/mémoire/délais, erreurs et sorties différées, stdin et
checkpoints : chacun représentable en IR SSA avec invariants
vérifiés (dominance, terminateur unique, capacités déclarées,
checkpoints aux points obligatoires).

## Vérificateur
Détecte théoriquement : références SSA invalides, dominance,
types, terminateurs, capacités insuffisantes, effets non
déclarés, checkpoints absents, consommation de flux incorrecte,
sérialisation non canonique.

## Backend
IR vérifiée → x86-64 ELF, ABI documentée, runtime minimal arène,
musl statique. ARM64 : sélection d'instructions et ABI propres,
IR commune inchangée.

## Bootstrap
G0 interprété, G1 natif comparé à l'oracle, G2 auto-hébergé bit à
bit ; parité prouvée par 311 tests, différentiels, qualification
PRoot/UML.

## Lacunes honnêtes
Fermetures différées (extension versionnée), représentation exacte
des seq réitérables en IR à préciser, coût des checkpoints à
calibrer par mesure. Aucune ne bloque le premier développement
borné ; chacune est documentée et soumise à arbitrage.

## Verdict
Spécification suffisamment complète pour commencer sereinement un
premier lot borné, sur GO distinct de Rom.
