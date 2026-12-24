SubQ, GO LOT 2 ZYQ — flux, stdin, fichiers, capacités, ??, diagnostics
JSON, validé par Rom le 2026-12-23.

Le lot 1 est clôturé et fusionné sur main (26c71a9, 100/100 tests).
ZYQ devient maintenant un outil de pipeline Unix réel, en un seul
processus, sans chargement intégral des flux.

BASE ET PÉRIMÈTRE
- Base : main à 26c71a937e4765752b23608a2c92bfbb117ce50c, à vérifier
  avant toute modification. Si main a bougé, arrête-toi et rapporte.
- Branche dédiée feat/phase1-lot2-streams, jamais de travail direct sur
  main. Corrections poussées sur la branche pour audit Muse.
- Références normatives : docs/specification-en.md (fait foi),
  specification-fr.md, architecture.md, corpus-normatif.md,
  test-matrix.md, roadmap.md. docs/history/ est une archive.
- Aucune fusion sur main, aucun tag, aucune release, aucune publication
  de crate, aucun lot 3, aucun benchmark comparatif, aucune modification
  des autres projets Ruraam, aucune intervention sur le S24+ de Rom.
- Ne supprime ni n'affaiblis les 100 tests existants ni les cas
  normatifs des lots précédents. Les cas lot 2 de la matrice (V14, V15,
  I14) deviennent exigibles ; ce sont des minimums, pas des plafonds.

SOUS-ÉTAPE 2A — FLUX ET STDIN
- Valeur flux à consommation unique : stdin (lignes), lines(path).
- Traitement ligne par ligne, mémoire O(plus longue ligne), jamais de
  chargement intégral. first/take/any/all laissent le reste du flux
  ouvert ; fermeture à épuisement, erreur ou abandon de la dernière
  référence. Un flux temporaire se ferme après arrêt anticipé.
- Pipelines Unix natifs : lecture progressive stdin, résultats stdout,
  diagnostics exclusivement stderr, codes de sortie documentés,
  pipe fermé sur stdout = sortie propre et silencieuse code 0,
  SIGINT = 130.
- Preuves obligatoires, sorties brutes rapportées :
  printf 'a\nERROR x\nb\nERROR y\n' | zyq -e '>count(stdin|?contains(_,"ERROR"))' → 2
  Un flux de plusieurs millions de lignes traité sous limite mémoire,
  démontré par le comportement, pas par affirmation.

SOUS-ÉTAPE 2B — FICHIERS ET ENVIRONNEMENT
- read/write/list_dir/env/args selon la table normative, erreurs
  opérationnelles structurées et localisées.
- zyq - : programme lu sur stdin, flux stdin alors indisponible avec
  diagnostic explicite.
- Scripts .zyq exécutables par shebang.

SOUS-ÉTAPE 2C — ?? ET ERREURS RÉCUPÉRABLES
- a ?? b paresseux : b évalué seulement si a est none ou lève une
  erreur opérationnelle (E/S, conversion, clé/index absent, variable
  d'environnement absente).
- Erreurs de programmation jamais récupérables : type, arité, nom
  indéfini, dépassement, division par zéro, capacité refusée.
- Diagnostic supprimé conservé, accessible par last_error().
- Associativité à droite : a??b??c = a??(b??c), paresse démontrée.

SOUS-ÉTAPE 2D — CAPACITÉS
- Distinction requises / accordées / utilisées. Manifeste déclaratif
  seulement : un script ne peut jamais s'accorder de permissions.
- Sans manifeste : CLI accorde tout, le script tourne comme
  l'utilisateur. Avec manifeste : capacité absente = refusée.
- Refus = E_CAPABILITY, jamais récupérable par ??.
- zyq-core reste sans E/S implicite : les capacités passent par
  l'interface de l'hôte, core ne dépend toujours de rien.

SOUS-ÉTAPE 2E — DIAGNOSTICS JSON
- Rendu JSON des diagnostics : code stable, span (ligne/colonne base 1,
  colonne en points de code Unicode, offsets UTF-8 début/fin exclue),
  message, suggestion. Cohérence stricte avec le rendu texte.
- Complète les positions attendues des tests concernés dans la matrice.

CRITÈRES D'ACCEPTATION
- Tous les tests des lots 1 et 2, plus tests unitaires, d'intégration et
  de non-régression nécessaires : flux partiellement consommés, erreurs
  différées en cours de flux, ?? sur chaque catégorie d'erreur,
  capacités accordées/refusées/absentes, pipe fermé, shebang.
- Exigés et rapportés avec sorties réelles :
  cargo fmt --all -- --check
  cargo clippy --workspace --all-targets -- -D warnings
  cargo test --workspace
  cargo test --workspace --release
  cargo build --release
- Zéro dépendance externe sauf justification écrite, aucun unsafe,
  aucune délégation à un interpréteur ou outil externe.
- Commits progressifs propres et traçables ; rapport par sous-étape :
  SHA, fonctionnalités réelles, tests ajoutés, résultats obtenus,
  sorties brutes, anomalies, écarts de spécification, limites restantes.
  Si l'implémentation révèle une contradiction de spécification,
  documente-la et synchronise EN/FR dans le même commit, comme au lot 1.
- Rapport final dans docs/ : SHA initial et final, taille et
  dépendances du binaire, SHA-256, limites restantes.

Muse conserve son rôle d'architecte et d'auditeur indépendant : tes
résultats seront vérifiés directement dans le dépôt, même si tous les
tests annoncés sont verts. Aucune fusion sans validation de Rom.

GO. Premier objectif : compter les lignes ERROR d'un flux stdin en un
seul processus ZYQ.
