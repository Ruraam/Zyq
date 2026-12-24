SubQ, LOT 4 ZYQ — API embarquable publique, arène et limites
durcies, qualification. GO de Rom le 2026-12-23.

Les lots 1 à 3 sont clôturés et fusionnés sur main
(75426f4c89bae79e6cfab67ff9c00fadac03ad21, PR #4, README préservé,
183 tests). ZYQ devient maintenant un moteur qu'un hôte Rust peut
embarquer en confiance : instances isolées, limites réelles, aucune
surprise.

BASE ET GARDE-FOUS
- Base : main à 75426f4c89bae79e6cfab67ff9c00fadac03ad21, à vérifier
  avant toute modification. Branche dédiée feat/phase1-lot4-embed.
- Aucun des 183 tests existants supprimé, ignoré ni affaibli. Cas
  L4-01 à L4-06 de la matrice exigibles.
- Aucune fusion, tag, release, publication de crate, benchmark
  comparatif, JSON, error-handling avancé ni extension stdlib : ce
  sont des réserves documentées, après le lot 4.
- Zéro dépendance externe, aucun unsafe, Rust stable.
- Interfaces publiques choisies faute de spécification : listées
  dans le rapport pour validation de Rom.

4A — API EMBARQUABLE PUBLIQUE (zyq-core, puis zyq-std)
- Créer une instance, évaluer du code, recevoir une valeur ou un
  diagnostic structuré, sans E/S implicite.
- Valeurs exposées à l'hôte : copies ou poignées liées à la durée
  de vie de l'instance, jamais de référence pendante.
- exit(code) en embarqué lève un ExitSignal rendu à l'hôte, ne
  termine jamais le processus hôte. Le CLI garde son comportement.
- Capacités accordées par l'hôte uniquement ; refus non
  récupérable, comme en CLI.
- Fonctions natives de l'hôte : code de confiance, hors confinement,
  documenté comme tel. Réentrance en E_REENTRANT, jamais panique.

4B — LIMITES DURCIES
- Profondeur d'appel configurable, borne réelle testée sur pile
  réduite (TEST-01 : garde par profondeur, limite documentée).
- Fuel / échéance coopératifs : un programme infini s'arrête avec un
  diagnostic propre ; un appel natif bloquant n'est pas contrôlé,
  documenté.
- Limite mémoire d'instance comptabilisée : dépassement en erreur
  structurée autant que possible, aucune garantie anti-OOM absolue
  prétendue.

4C — ARÈNE (ARCH-01)
- Le registre d'arène est O(n) par enregistrement, potentiellement
  quadratique. Corrige ou borne : liste libre / emplacements
  générationnels, temporaires libérés, cycles récupérés à la
  destruction de l'instance de façon déterministe.
- Preuve par test : création massive d'objets sans croissance
  quadratique observable, destruction propre avec cycles.

4D — QUALIFICATION
- Cinq commandes Cargo habituelles, sorties réelles, debug et
  release.
- Exemple d'embarquement réel compilé et exécuté (pas simulé).
- Documentation EN/FR synchronisée, rapport
  docs/phase1-lot4-report.md : SHA, fonctionnalités réelles, tests,
  sorties brutes, taille et SHA-256 du binaire, limites restantes.
- Qualification ARM64 et x86-64 sur le commit final, ARMv7
  ultérieurement.
- Audits indépendants Muse et ChatGPT sur le commit final, fusion
  après validation de Rom, vérification de main après fusion.
