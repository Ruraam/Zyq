# ZYQ — note d'arbitrage préalable au Lot A (2026-12-24)

Conception uniquement, aucun GO implicite, 311 tests référence.

## 1. Fermetures
Environnement explicite, typé, immuable, capture par valeur,
variables énumérées, aucune capture implicite, aucun état mutable
partagé artificiel, extension versionnée. Point de vigilance
honnête : la sémantique actuelle capture par référence (fermetures
par référence, variable de boucle fraîche) — la capture par valeur
ne représente pas toutes les situations existantes ; écart à
arbitrer explicitement, hypothèse non démontrée signalée.

## 2. seq réitérables
Distinction explicite séquence réitérable (état indépendant par
parcours, ré-itération ré-exécute) contre flux consommable
(consommation et fermeture explicites). Vérificateur anti-usages
incohérents, aucune matérialisation implicite, lines() préservée.

## 3. Checkpoints
Trois niveaux distingués : fuel déterministe, mémoire par
réservations/libérations documentées, temporel mesuré réel.
Calibration sans affaiblir les garanties.

## Conséquences
Structures IR, invariants, exemples, backends x86-64/ARM64,
conformité contre oracle. Décision Rom sur les trois points,
puis éventuellement Lot A.
