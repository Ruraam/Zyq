# Lot transversal de consolidation — bloquant avant v0.1

Après B4 et B5, sur autorisation distincte de Rom. Issu des audits
Iceman (main 1894c79), Claude (branche B3 613b5df) et ChatGPT.
Chaque sous-lot : mandat normatif, non-régression, preuves réelles,
audits indépendants, validation de Rom. Rust stable, zéro
dépendance sauf arbitrage explicite, aucun unsafe.

- D1 Capacités : permissions demandées/accordées/utilisées
  séparées ; CLI restrictive par défaut étudiée (--allow/--deny/
  --allow-all explicite) ; manifeste jamais source autonome
  d'autorisation ; arbitrage normatif de Rom avant implémentation.
- D2 Robustesse syntaxique : profondeurs parseur/AST bornées,
  diagnostic structuré plutôt qu'arrêt brutal.
- D3 Ressources : comptabilisation cumulative allocations
  temporaires simultanées, matérialisations, anciennes primitives,
  E/S hôte, longueur maximale des lignes ; aucune promesse anti-OOM
  absolue.
- D4 CLI et processus : options fuel/mémoire/échéance, timeout de
  run, libération des ressources, limites descendants documentées.
- D5 Portabilité et distribution : MSRV explicite, préférence Rust
  1.85.1 Debian 13 si réalisable, qualification plateformes,
  LICENSE MIT, CI reproductible.
- D6 Maintenance : découpage d'interp.rs sans changement de
  comportement, documentation, inventaire des doublons avant toute
  suppression d'archives.

Évolutions distinctes hors consolidation : écriture atomique,
confinement par chemins, flux binaires (validation de Rom).

Doctrine d'audit (Rom, 2026-12-23) : ChatGPT = second regard, pas
autorité. Muse produit son verdict depuis code/spec/tests réels,
cherche activement ce qui échappe à ChatGPT, ne tient pas une
réserve pour levée parce que ChatGPT la valide ; divergence =
preuves des deux côtés, arbitrage de Rom. Complémentarité >
consensus.

Distribution autonome (proposition ChatGPT, 2026-12-23) : binaires
statiques musl ARM64/x86-64, ARMv7 après qualification, aucune
bibliothèque partagée à l'exécution, vérification ELF/taille/
SHA-256/qualification matérielle, Bionic natif séparé de
Termux/PRoot. Liaison statique de libc ≠ suppression de libc
(étude ultérieure éventuelle, pas de réécriture prématurée).
