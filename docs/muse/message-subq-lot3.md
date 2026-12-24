SubQ, GO LOT 3 ZYQ — dictionnaires complets, expand/check, REPL,
processus run, validé par Rom le 2026-12-23, compléments ciblés intégrés.

Les lots 1 et 2 sont clôturés et fusionnés sur main (cf536f9,
149 tests). ZYQ devient maintenant un langage complet au quotidien :
données structurées, introspection de ses propres programmes,
interaction, et orchestration de processus sans shell.

BASE ET PÉRIMÈTRE
- Base : main à cf536f939c89f6cd0f9004b8180383e02ad3a4a4, à vérifier
  avant toute modification. Si main a bougé, arrête-toi et rapporte.
- Branche dédiée feat/phase1-lot3-dicts-tools, jamais de travail direct
  sur main. Travaux poussés sur la branche pour audits Muse et ChatGPT.
- Références normatives : docs/specification-en.md (fait foi),
  specification-fr.md, architecture.md, corpus-normatif.md,
  test-matrix.md, roadmap.md. docs/history/ est une archive.
- Aucune fusion sur main, aucun tag, aucune release, aucune publication
  de crate, aucun lot 4, aucun benchmark comparatif, aucune
  optimisation prématurée, aucune modification des autres projets
  Ruraam, aucune intervention sur le S24+ de Rom.
- Ne supprime ni n'affaiblis les 149 tests existants ni les cas
  normatifs des lots précédents. Les cas lot 3 de la matrice (V09, I07)
  deviennent exigibles ; ce sont des minimums, pas des plafonds.

SOUS-ÉTAPE 3A — DICTIONNAIRES COMPLETS
- {"a":1,"b":2}, ordre d'insertion garanti, aucune syntaxe de méthode :
  get(d,k,defaut), keys/values/items, group_by.
- Clés none, bool, int, float, str ; 1 et 1.0 même clé, -0.0 et 0.0
  même clé, NaN refusé. Clé absente = E_KEY opérationnelle, récupérable
  par ?? ; get avec défaut ne lève pas.
- Égalité structurelle sans ordre, copie superficielle, cycles affichés
  {...} sans récursion infinie, mutation pendant itération en
  E_MUTATION, aliasing documenté et vérifié.
- Preuves : d={"a":1}; >get(d,"z",10) → 10 ; >d["z"] → E_KEY.
- Égalité structurelle sûre en présence de cycles, y compris entre deux
  dictionnaires distincts (paires visitées, jamais de récursion infinie).
- Cohérence entre égalité numérique et hachage des clés, notamment
  autour de 2^53 et des limites i64 : deux clés égales au sens de ==
  doivent se retrouver, deux clés distinctes ne doivent jamais fusionner.
- Remplacer la valeur d'une clé existante conserve sa position
  d'insertion.

SOUS-ÉTAPE 3B — zyq expand
- Forme dépliée du programme et plan d'exécution explicite : ce qui est
  paresseux, ce qui matérialise, complexités quand elles sont connues.
- expand ne doit jamais exécuter le programme ni produire d'effets de
  bord. Sortie stable et testée sur les exemples du corpus, y compris
  placeholders et pipelines.
- Distinguer les propriétés prouvées statiquement de celles qui
  dépendent des valeurs à l'exécution ; afficher une complexité
  inconnue lorsque l'analyse ne permet pas de la déterminer, jamais
  une complexité devinée.
- Absence totale d'exécution de fonctions utilisateur démontrée par
  test (effet de bord observable qui ne doit pas se produire).

SOUS-ÉTAPE 3C — zyq check
- Analyse statique : syntaxe, portées, capacités requises déclarées.
  Les capacités effectivement utilisées ne sont observables qu'à
  l'exécution : check ne doit jamais prétendre le contraire.
- Diagnostics localisés, rendus texte et JSON cohérents avec le reste,
  codes de sortie documentés. check n'exécute rien : même distinction
  prouvé statiquement / dépendant de l'exécution, même absence
  démontrée d'exécution de fonctions utilisateur et d'effets de bord.

SOUS-ÉTAPE 3D — REPL
- zyq sans argument sur un terminal : affiche chaque expression, dernier
  résultat sous ans, erreurs sans quitter la session, état conservé
  entre les entrées, blocs multilignes gérés proprement.
- Comportement hors terminal défini et testé : pas de prompt parasite
  dans un pipeline.
- Variables et fonctions conservées après une erreur, testé.
- Mise à jour de ans définie précisément : quand elle change, quand une
  erreur ou une instruction sans valeur la laisse intacte.
- Expressions multilignes incomplètes poursuivies proprement, erreurs
  de syntaxe signalées sans perdre la session ni l'état.

SOUS-ÉTAPE 3E — run ET exit
- run(argv) sans shell : aucun découpage ni interprétation par un shell,
  résultat {"code","out","err"}, sorties plafonnées avec
  "truncated":true, signal en {"code":none,"signal":n}, échec de
  démarrage en erreur opérationnelle récupérable par ??.
- Capacité dédiée, refus non récupérable par ??. Aucune prétention de
  sandbox complète sans démonstration.
- Lecture concurrente de stdout et stderr : aucun interblocage quand
  l'enfant remplit un canal pendant qu'on lit l'autre, testé avec des
  sorties volumineuses sur les deux canaux.
- Après dépassement du plafond de capture, continuer à vider les
  canaux jusqu'à la fin de l'enfant, avec "truncated":true.
- Comportement de stdin de l'enfant défini explicitement et documenté.
- Récupération garantie des processus enfants terminés, aucun zombie.
- Limites documentées : processus bloquants, descendants de l'enfant,
  ce que run ne contrôle pas.
- exit(code) en CLI termine avec le code demandé ; la sémantique
  embarquée ExitSignal reste celle de la spécification (lot 4 pour
  l'API publique).

CRITÈRES D'ACCEPTATION
- Tous les tests des lots 1 à 3, plus tests unitaires, d'intégration et
  de non-régression nécessaires : dictionnaires cycliques, clés aux
  frontières numériques, expand sans effets de bord démontré, check sur
  programmes valides et invalides, REPL scripté de bout en bout, run
  avec code non nul, signal, sortie tronquée, programme introuvable,
  arguments contenant espaces et métacaractères shell.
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
  documente-la et synchronise EN/FR dans le même commit, comme aux
  lots précédents. Les interfaces publiques non spécifiées que tu dois
  choisir sont listées explicitement dans le rapport pour validation.
- Rapport final dans docs/ : SHA initial et final, taille et
  dépendances du binaire, SHA-256, limites restantes, qualification
  ARM64 et x86-64 sur le commit final.

Muse et ChatGPT auditeront indépendamment le commit final, comme au
lot 2. Aucune fusion sans validation de Rom, vérification de main
après fusion, lot 4 sur autorisation distincte.

GO. Premier objectif : d={"a":1}; >get(d,"z",10) → 10, et un plan
expand qui montre la paresse au lieu de la promettre.
