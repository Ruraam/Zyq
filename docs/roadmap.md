# ZYQ — Feuille de route

Phase 0 terminée : spécification consolidée, architecture, corpus normatif,
matrice de tests. Phase 1 en quatre lots, chacun exigeant tous les tests de
son périmètre dans `test-matrix.md` et conservant ceux des lots précédents.
Les tests futurs sont hors périmètre, jamais comptés comme réussis. Aucun
contournement par simulation ou résultat codé en dur.

- Lot 1 : premier interpréteur exécutable — workspace, lexer, parser
  arithmétique et évaluateur minimal dès la première sous-étape, puis
  scalaire complet, fonctions, listes, plages, séquences, vectoriel,
  placeholders, fichiers `.zyq`, mode `-e`.
- Lot 2 : flux, stdin, fichiers, capacités, `??`, diagnostics JSON.
- Lot 3 : dictionnaires complets, `expand`/`check`, REPL, processus `run`.
- Lot 4 : API embarquable publique, arène et limites durcies, qualification.

Construire d'abord, benchmarks ensuite. Aucune fusion, tag ou release sans
validation de Rom.
