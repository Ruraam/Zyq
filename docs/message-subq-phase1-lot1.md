# Message définitif pour SubQ — ZYQ phase 1, lot 1

**Statut : PRÉPARÉ, NON ENVOYÉ. Envoi uniquement après GO explicite de Rom.
Aucun dépôt distant, publication, fusion, tag ou release sans sa validation.**

---

SubQ, lancement de la phase 1 de ZYQ (« Zik », `.zyq`, commande `zyq`),
langage interprété ultra-concis de Ruraam Technologies, Rust stable depuis
zéro, indépendant de SPYK. *Write less. Run fast.* Construire d'abord,
benchmarks ensuite ; tests fonctionnels dès le premier code ; aucune
promesse de performances sans mesures ; aucun compromis silencieux sur la
correction.

Seules références normatives actives, sur le dépôt Ruraam/Zyq :
`docs/specification-en.md` (normative), `docs/specification-fr.md`,
`docs/architecture.md`, `docs/corpus-normatif.md`, `docs/test-matrix.md`,
`docs/roadmap.md`. Les documents de `docs/history/` sont historiques et
remplacés, ne pas les suivre en cas de conflit.

## Architecture imposée

`zyq-core` ne dépend de rien, `zyq-std` dépend de core, `zyq-cli` dépend de
core et std. Rust stable, bibliothèque standard uniquement, toute
dépendance externe justifiée par écrit. Linux et Android/Termux d'abord,
x86_64 et ARM64, rootless, aucun runtime externe, aucun LLVM.

## Lot 1 en sous-étapes vérifiables

1. **Premier binaire réel** : workspace, lexer, parser arithmétique et
   évaluateur minimal réutilisables, diagnostics structurés, CLI `-e`.
   Preuve : `zyq -e '2+3*4'` → `14`. Aucune implémentation jetable ni
   résultat simulé.
2. **Scalaire complet** : AST avec spans, résolution des portées, variables,
   constantes, conditions, boucles, fonctions, récursion, fermetures.
   Preuve : `zyq -e '2^32'` → `4294967296`.
3. **Vectoriel** : listes, plages et séquences paresseuses réitérables,
   opérateurs vectoriels, placeholders, map, filtre, réductions.
   Preuves : `zyq -e '+/(2..100..2)^2'` → `171700`,
   `zyq -e '1..5|(_*_)'` → `[1, 4, 9, 16, 25]`.
4. **Fichiers et qualification** : exécution `.zyq`, `-e` sans double
   affichage, arène d'instance à registre faible, tests du lot verts.

Chaque sous-étape : tests verts et rapport honnête avant la suivante.
Preuve finale : un véritable fichier `.zyq` avec fonctions, variables,
conditions et opérations vectorielles, exécuté de bout en bout.

## Critères d'acceptation

Exactement les tests de lot 1 de `docs/test-matrix.md`, y compris les
tests syntaxiques de priorité S01 à S11, en tests automatisés, sorties,
codes d'erreur et positions exacts selon la convention des diagnostics
de la spécification. A01 et A02 du deuxième audit sont corrigés dans la
spécification consolidée et doivent être éprouvés par de vrais tests de
parsing dès le lot 1, notamment `a=[2,4,6]; >a|(_*2)*2+1` → `[9, 17, 25]`. Les tests des
lots 2 à 4 sont hors périmètre, jamais comptés comme réussis. Aucun
contournement par simulation ou résultat codé en dur. Parenthesages
canoniques et AST de la spécification §3 vérifiés. Aucun panic sur entrée
invalide. Écarts avec la spécification signalés, jamais corrigés en silence
ni par extension de périmètre.

Hors lot 1 : flux et capacités (lot 2), dictionnaires complets,
`expand`/`check`/REPL/`run` (lot 3), API embarquable publique (lot 4),
modules, CSV/JSON, regex, VM bytecode, optimisations de performance.

Aucune extension de périmètre, aucune fusion, aucun tag, aucune release
sans validation de Rom. Un lot à la fois.
