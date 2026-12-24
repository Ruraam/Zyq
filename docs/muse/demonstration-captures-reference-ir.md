# ZYQ — démonstration captures par référence en IR SSA

Documentaire, 2026-12-24. NO-GO Lot A provisoire respecté.
Confrontée à la sémantique oracle : fermetures par référence,
variable de boucle fraîche par itération, aliasing documenté.

## Modèle
Environnement explicite typé de cellules référencées : chaque
capture est une référence explicite vers une cellule de variable,
pas une copie. Alias préservés : deux fermetures capturant la même
variable voient les mêmes modifications. Durée de vie = arène
d'instance, échappement sûr tant que l'arène vit, documenté.

## Cas couverts
Capture simple, captures multiples, alias entre fermetures,
modification observable après création, variable de boucle fraîche
(cellule neuve par itération), échappement hors portée initiale,
erreurs et cas limites au contrat gelé.

## Invariants vérificateur
Références typées et dominées, environnement énuméré
explicitement, aucune capture implicite, durée de vie bornée par
l'arène, pas d'ownership généralisé.

## Backends
x86-64 et ARM64 : cellules en arène, pointeurs explicites, aucune
hypothèse d'architecture dans l'IR.

## Extension requise
Type cellule/référence explicite dans l'IR — correction
documentaire proposée à l'arbitrage de Rom, conséquences bornées
au modèle de valeurs, aucune sémantique source modifiée.
