# ZYQ L3 MIR — cadrage d'architecture Muse (2026-12-24)

Base a5dd288, L1 SSA + L2 lowering audités. Conception
uniquement, aucune implémentation autorisée.

## Modèle MIR et invariants
MIR = couche entre SSA et backends : blocs de base, instructions
explicites mémoire/références, effets et capacités hérités SSA.
Invariants : toute référence a une provenance, tout emprunt a
une fin explicite, aucune utilisation après EndBorrow.

## Propriété, emprunt, durée de vie
Cellules Cell/Ref de la conception self-hosting : identité,
mutabilité, arène, alias préservés, cellule fraîche par
itération. Emprunt = LoanId unique, provenance = cellule +
point de programme, durée bornée par EndBorrow explicite.

## LoanId, provenance, EndBorrow
LoanId opaque monotone par fonction. Provenance aux jonctions
CFG : union des provenances entrantes, rejet si ambiguïté non
résolue. Affectations/déplacements/appels propagent ou terminent
les emprunts selon règles écrites avant code.

## CFG et jonctions
Paramètres de bloc comme SSA, pas de phi implicite. Jonction =
vérification de cohérence des emprunts vivants sur tous les
chemins entrants.

## Vérificateur indépendant
Algorithme interprocédural à point fixe, diagnostics numérotés
MIR-xxx propres à Zyq, cas négatifs obligatoires : usage après
EndBorrow, double emprunt mutable, échappement hors arène.

## Tests avant implémentation
Matrice positifs/négatifs définie avant code, différentiel
oracle Rust, aucun compte de tests annoncé sans exécution.
