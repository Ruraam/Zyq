# ZYQ — architecture self-hosting consolidée (2026-12-23)

Conception uniquement. Aucun développement, dépôt inchangé,
interfaces v0.1 et D1–D6 gelés.

## Arbitrages Rom
1. IR SSA typée : blocs de base, graphe de contrôle explicite,
   effets/capacités explicites, budgets visibles, sérialisation
   déterministe.
2. Runtime arène conservé, couche isolée pour évolution ultérieure,
   ni GC ni ownership généralisé au premier compilateur.
3. Backend x86-64 Linux d'abord (ELF, ABI documentée, exécution
   native, runtime minimal, musl statique), ARM64 prévu dès l'IR,
   deuxième cible de qualification, aucune hypothèse x86-64 dans
   l'IR.
4. Oracle Rust maintenu jusqu'à validation complète G2 :
   compilation autonome, reproductibilité bit à bit environnements
   propres, parité sémantique, 311 tests, différentiels et cas
   limites, qualification native x86-64 et ARM64. Ensuite retrait
   de la production, conservation comme référence historique.

## Conséquences
SSA + budgets/capacités explicites = optimiseur contraint par les
contrats gelés. Arène isolée = runtime remplaçable. x86-64 d'abord
= qualification i7-860 naturelle, ARM64 sans refonte IR.

## Risques
Performance G0, dérive sémantique, taille backend, double
maintenance — mitigés par oracle permanent et périmètre gelé.

## Contradictions
Aucune relevée entre les quatre arbitrages et les contrats gelés.
Conception définitive au sens documentaire ; développement sur
GO distinct de Rom après stabilisation v0.1.
