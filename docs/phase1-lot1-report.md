# ZYQ phase 1, lot 1 — rapport d'implémentation

Mise à jour lot 1-bis (corrections et qualification) :
voir `phase1-lot1-bis-report.md`.

Statut : lot 1 terminé sur la branche locale `feat/phase1-lot1-interpreter`,
sans push, fusion, tag ni release (validation de Rom requise).

Base vérifiée avant toute modification : `main` =
`03679e9bdfcbf5717cbb0c5c9a8f703f41aac385` (le distant n'a pas bougé).

## Livré

Workspace Cargo à trois crates, sans cycle :

- `zyq-core` : lexer à positions, parseur déterministe, AST à spans,
  diagnostics structurés, interpréteur de référence, arène d'instance.
- `zyq-std` : bibliothèque standard native (collections, conversions,
  chaînes, mathématiques, ordre supérieur, état du moteur).
- `zyq-cli` : binaire `zyq` (`-e`, fichier `.zyq`, `-`).

Aucune dépendance externe : `Cargo.lock` ne contient que les trois crates du
workspace. Aucun `unsafe`, aucun LLVM, aucun JIT, aucun runtime externe.

## Sous-étapes

1A. Premier binaire réel : lexer, parseur, évaluateur, diagnostics, CLI.
1B. Cœur scalaire : variables, `const`/`local`, portées, typage dynamique
strict, entiers/flottants (dépassement = erreur), booléens, conditions,
boucles, fonctions, récursion, fermetures par référence, profondeurs
bornées.
1C. Identité vectorielle : listes, plages paresseuses, séquences
réitérables, opérateurs vectoriels, placeholders désucrés par le parseur,
`map`, filtre, réductions, masques, diffusion scalaire, `==` structurel et
`eq()` élémentaire, `list()`.
1D. Qualification : fichiers `.zyq`, `-e` sans double affichage,
arène à registre faible et destruction déterministe des cycles,
diagnostics sur `stderr`, codes de sortie 0/1/2, programme de démonstration
(`examples/demo.zyq`), tests de robustesse.

## Preuves brutes

```
zyq -e '2+3*4'              => 14
zyq -e '2^32'               => 4294967296
zyq -e '+/(2..100..2)^2'    => 171700
zyq -e '1..5|(_*_)'         => [1, 4, 9, 16, 25]
zyq -e 'len(1..1000000000)' => 1000000000   (real 0m0.003s)
zyq -e 'a=[2,4,6]; >a|(_*2)*2+1' => [9, 17, 25]
```

Les grandes plages ne sont pas matérialisées : `len` et l'indexation sont
O(1), `first(1..1000000000|(_*2))` et `list(take(3,1..1000000000|(_*2)))`
ne tirent que les éléments nécessaires. La suite complète tourne en 0,14 s
pour `zyq-std`, ce qui serait impossible avec une matérialisation.

## Tests

`cargo test --workspace` :

```
zyq-cli  tests/cli.rs        12 passed
zyq-core unittests          31 passed
zyq-std  tests/semantics.rs  31 passed
```

Les 46 cas du lot 1 sont couverts : les 35 cas initiaux et P01–P04 dans les
tests CLI et sémantiques, S01–S10 par des tests d'AST dans `zyq-core`
(parenthésage canonique et forme structurelle), S11 dans les tests CLI.
Tests supplémentaires : lexer, positions Unicode, priorités, placeholders,
plages extrêmes, arène, cycles, récursion bornée, paresse, réitération,
captures, mutation pendant itération, dictionnaires de base, `??`, copies,
multiligne, entrées invalides sans panic, entrées profondément imbriquées.

## Points d'audit

- A01 : `a=[2,4,6]; >a|(_*2)*2+1` donne bien `[9, 17, 25]`. La cause d'un
  premier écart venait de la gloutonnerie de `bound_expr` : la lecture des
  plages a été corrigée pour respecter la précédence normative
  (plage < additif < produit < pipe), sans traitement particulier.
- A02 : `break`, `continue`, placeholder primaire et
  `stdin|split(_," ")[2]` sont réellement parsés/exécutés par des tests.
- A03 : signatures du lot 1 complétées au fil de l'implémentation ; les
  groupes hors lot (flux, capacités, `exit`) restent documentés comme tels.
- A04 : l'ancienne liste « Pure » a été retirée de la spécification EN et FR.
- A05 : pipes échappés dans les tableaux du corpus et de la matrice
  (V03, V14, V18, V19, I03, P04).
- A06 : convention appliquée dès le premier code (ligne/colonne base 1,
  colonne en points de code, offsets UTF-8, fin exclue) et testée.

## Écarts et corrections documentés

1. S06/S07 de la matrice (`a+b|f`, `a*b|f`) étaient en contradiction avec
   la grammaire en couches et avec la note de précédence de la phase 0.
   La grammaire donne `a+(b|f)` et `a*(b|f)` ; aucune précédence unique ne
   peut satisfaire à la fois S05 et `(a+b)|f`. Les formes canoniques ont été
   corrigées dans `specification-en.md`, `specification-fr.md` et
   `test-matrix.md` (même commit), conformément à A01.
2. S10 : `(2..11)|f` est une forme évaluée à la main. Aucun repliement de
   constantes n'est fait par le parseur ; le test vérifie l'AST réel
   `Pipe(Range(Add(1,1), Add(10,1)), f)`, donc que le pipe porte sur toute la
   plage et non sur `10+1`.

## Limites assumées du lot 1

- Profondeur d'appel bornée à 64 (`E_DEPTH`) et imbrication syntaxique à
  128 (`E_SYNTAX`) : garde-fous anti-débordement de pile, à durcir au lot 4.
- Flux, `stdin`, capacités, `exit`, dictionnaires complets, `expand`,
  `check`, REPL, `run`, API embarquable publique et diagnostics JSON sont
  hors lot 1 (lots 2 à 4). Les fonctions à capacités enregistrées refusent
  explicitement par `E_CAPABILITY`, sans simulation.
- `SIGINT 130` et le pipe cassé sont traités au niveau CLI pour le pipe
  cassé (sortie propre 0) ; l'interruption est laissée au lot de
  qualification.

## Vérifications exigées

```
$ cargo fmt --all -- --check
(exit 0, aucune sortie)

$ cargo clippy --workspace --all-targets -- -D warnings
    Checking zyq-core v0.1.0
    Checking zyq-std v0.1.0
    Checking zyq-cli v0.1.0
    Finished `dev` profile ...
```
