# Message préparé pour SubQ — ZYQ phase 1, lot 1

**Statut : PRÉPARÉ, NON ENVOYÉ. Envoi uniquement après GO explicite de Rom.
Aucun dépôt distant, publication, fusion, tag ou release sans sa validation.**

---

SubQ, lancement de la phase 1 de ZYQ (« Zik », `.zyq`, commande `zyq`),
langage interprété ultra-concis de Ruraam Technologies, implémenté depuis
zéro en Rust stable, indépendant de SPYK. *Write less. Run fast.*
Construire d'abord, benchmarks ensuite ; tests fonctionnels dès le premier
code ; aucune promesse de performances sans mesures ; aucun compromis
silencieux sur la correction.

Documents de référence (à joindre) : spécification 0C EN/FR, consolidation
0C-bis EN/FR **avec ses corrections finales §10 qui font foi**, architecture
0D, corpus normatif corrigé.

## Architecture imposée

Workspace Cargo : `zyq-core` (moteur, aucune E/S implicite, ne dépend de
rien), `zyq-std` (dépend de core), `zyq-cli` (dépend de core et std).
Rust stable, bibliothèque standard uniquement ; toute dépendance externe
exige une justification écrite. Linux et Android/Termux d'abord, x86_64 et
ARM64, installation rootless, aucun runtime externe, aucun LLVM.

## Lot 1 en sous-étapes vérifiables

1. **Squelette** : workspace, lexer avec positions, diagnostics structurés
   à codes stables, CLI minimale. Preuve : `zyq -e '2+3*4'` → `14`.
2. **Scalaire** : parser EBNF 0C-bis (montée de priorité, une seule
   dérivation), AST avec spans, résolution des portées, variables,
   constantes, conditions, boucles, fonctions et récursion. Preuve :
   `zyq -e '2^32'` → `4294967296`.
3. **Vectoriel** : listes, plages paresseuses, séquences paresseuses
   réitérables, opérateurs vectoriels, placeholders `_`/`_1`, map, filtre,
   réductions. Preuves : `zyq -e '+/(2..100..2)^2'` → `171700` et
   `zyq -e '1..5|(_*_)'` → `[1, 4, 9, 16, 25]`.
4. **Fichiers et qualification** : exécution de fichiers `.zyq`, mode `-e`
   sans double affichage, arène d'instance à registre faible et destruction
   déterministe, corpus normatif complet en tests automatisés.

Chaque sous-étape : tests verts et rapport honnête avant la suivante.
Preuve finale du lot : un véritable fichier `.zyq` avec fonctions,
variables, conditions et opérations vectorielles, exécuté de bout en bout.

## Critères d'acceptation

- Corpus normatif V01–V20, I01–I14 (I13a/I13b inclus) en tests, sorties,
  codes d'erreur et positions exacts.
- Parenthesages canoniques 0C-bis §1 vérifiés par tests d'AST.
- Compteur de fermeture 1 2 3, capture par itération, égalité structurelle
  et `eq()`, dépassements en erreur, aucun panic sur entrée invalide.
- Écarts avec la spécification signalés dans le rapport, jamais corrigés
  en silence ni par extension de périmètre.

Hors lot 1 : flux stdin/fichiers et capacités (lot 2), `expand`/`check`/
REPL/`run` (lot 3), API embarquable publique (lot 4), modules, CSV/JSON,
regex, VM bytecode, optimisations de performance.

Aucune extension de périmètre, aucun dépôt distant, aucune publication sans
validation de Rom. Un lot à la fois.
