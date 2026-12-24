# ZYQ — spécification IR SSA v0.1 consolidée (2026-12-24)

Conception documentaire uniquement. Interfaces v0.1 gelées,
D1–D6 inchangés, aucun code ni dépôt modifié.

## Arbitrages Rom intégrés
1. Fermetures différées : pas de closures générales dans l'IR
   initial, extension versionnée prévue, aucune capture implicite,
   environnement explicite si nécessaire à l'existant, aucune
   fonctionnalité source ajoutée.
2. Flux paresseux explicites : type flux distinct des collections,
   création/consommation/fermeture explicites, sémantique lines()
   préservée, pas de matérialisation systématique, mémoire et
   capacités respectées, aucun effet caché, paresse conservée par
   le backend sans dépendance d'architecture.
3. Checkpoints hybrides déterministes : retour de boucle, frontière
   d'appel, réservation avant allocation, consommation d'élément
   de flux, opérations coûteuses explicites. Garanties
   fuel/mémoire/délais et erreurs validées préservées, pas de
   checkpoint par instruction, règles de coût documentées.

## Conséquences
Structures et opérations concernées, invariants du vérificateur,
sérialisation canonique, backends x86-64/ARM64 sans hypothèse
d'archi, conformité et non-régression contre l'oracle.

## Incompatibilités
Aucune relevée avec la sémantique ZYQ ni D1–D6. Implémentation
sur GO distinct après examen.
