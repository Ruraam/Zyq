# ZYQ — plan d'implémentation self-hosting (préparation, 2026-12-24)

Aucun lot autorisé par ce plan. Chaque lot : proposition, audit
indépendant, arbitrage, GO distinct, vérification avant fusion.
311 tests et D1–D6 préservés, interfaces v0.1 gelées, oracle Rust.

## Lacunes à préciser avant lot A
- Fermetures : environnement capturé explicite pour l'existant,
  aucune fonctionnalité source nouvelle.
- seq réitérables : représentation, cycle de vie, réitération,
  consommation IR.
- Checkpoints : protocole de mesure, coûts attendus, calibration
  sans affaiblir les garanties.
Décisions Rom : forme exacte de l'environnement, sémantique de
réitération seq en IR, seuils de calibration.

## Lots proposés
- A IR SSA : structures, types, blocs, valeurs, instructions,
  terminateurs, sérialisation canonique, conformité.
- B Vérificateur : dominance, typage, effets/capacités, budgets,
  flux, rejet mal formées.
- C Lowering : expressions, boucles, fonctions, collections,
  flux, capacités, erreurs différées.
- D Backend x86-64 : ELF, ABI, runtime minimal, musl statique,
  différentiels oracle. ARM64 prévu, qualification distincte.
- E Bootstrap : G0, G1, préparation G2, bit à bit.

Chaque lot : périmètre, dépendances, interfaces, fichiers,
acceptation, tests, risques, GO/NO-GO, retour arrière — détaillés
dans la proposition du lot avant tout GO.
