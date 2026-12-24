# ZYQ — IR SSA v0.1 consolidée avec Cell/Ref (2026-12-24)

Conception documentaire uniquement. NO-GO Lot A maintenu,
interfaces D1–D6 inchangées, dépôt inchangé.

## Cell/Ref
Cellule : emplacement identifié, mutabilité définie. Référence :
valeur typée vers une cellule précise, identité et durée de vie
contrôlées. Opérations explicites : création, référence, load,
store, capture. Alias préservés, cellule fraîche par itération de
boucle, échappement seulement si l'arène garantit la validité.

## Formalisation séparée de la dominance SSA
Identité des cellules, mutabilité, validité des références, durée
de vie des arènes, échappements, absence de références pendantes,
conservation des alias — chacune avec invariants du vérificateur
et cas négatifs rejetés (référence hors arène, store sur cellule
immuable, capture implicite, alias cassé, échappement non garanti).

## Confrontation oracle
Captures multiples, modifications observables, variables de
boucle, fermetures échappées : conformes à la sémantique Rust
(femertures par référence, boucle fraîche, aliasing documenté).

## Conformité proposée
Tests positifs et négatifs du vérificateur, différentiels oracle,
311 tests préservés. Lot A réexaminé après audit de cette
consolidation et arbitrage explicite de Rom.
