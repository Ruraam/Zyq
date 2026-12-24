SubQ, GO PHASE 1 — LOT 1 UNIQUEMENT, validé par Rom le 2026-12-23.
La phase de conception générale de ZYQ est terminée. Il est temps de
faire tourner notre propre langage.

DÉPÔT ET BASE
- Dépôt : Ruraam/Zyq
- Base : main à 03679e9bdfcbf5717cbb0c5c9a8f703f41aac385, à vérifier
  avant toute modification. Si main a bougé, arrête-toi et rapporte.
- Crée la branche feat/phase1-lot1-interpreter. Ne travaille jamais
  directement sur main.
- Références normatives actives : docs/specification-en.md (fait foi),
  docs/specification-fr.md, docs/architecture.md, docs/corpus-normatif.md,
  docs/test-matrix.md, docs/roadmap.md. docs/history/ est une archive,
  jamais une référence d'implémentation.

ARCHITECTURE
- Workspace Cargo : zyq-core (moteur indépendant, aucune E/S implicite),
  zyq-std (bibliothèque standard, dépend de core), zyq-cli (binaire zyq,
  dépend de core et std). Aucun cycle de dépendances.
- Rust stable, bibliothèque standard uniquement en v1 ; toute dépendance
  externe exige une justification écrite dans le rapport.
- Installation rootless, aucune compilation préalable des scripts,
  aucun LLVM dans le moteur, aucun JIT, aucun runtime externe.
- Aucun résultat simulé, aucun appel à un interpréteur externe, aucune
  implémentation jetable : chaque sous-étape étend le même code.

SOUS-ÉTAPE 1A — PREMIER BINAIRE RÉEL (priorité immédiate)
Workspace Cargo, trois crates, lexer avec positions, parseur arithmétique
réutilisable, AST initial avec spans, évaluateur réel, diagnostics
structurés, CLI minimale avec -e, tests automatisés dès le premier code.
Preuves obligatoires, sorties brutes à rapporter :
  zyq -e '2+3*4'   → 14
  zyq -e '2^32'    → 4294967296
Signale dès que ce premier binaire fonctionne, sans attendre la fin du
lot : Rom veut le compiler et l'utiliser sur sa Debian dès 1A.

SOUS-ÉTAPE 1B — CŒUR SCALAIRE
Variables, constantes, portées, typage dynamique strict, entiers et
flottants (dépassement = erreur, jamais de bouclage silencieux),
booléens, comparaisons, conditions, boucles, fonctions, récursion,
fermetures et captures par référence, erreurs numériques conformes à la
spécification, protection contre les profondeurs excessives.

SOUS-ÉTAPE 1C — IDENTITÉ VECTORIELLE
Listes, plages paresseuses, séquences seq paresseuses et réitérables,
opérateurs vectoriels, placeholders _ / _1 / _2, map, filtre, réduction,
masques booléens, diffusion scalaire, égalité structurelle == et
élémentaire eq(), matérialisation explicite par list().
Preuves obligatoires :
  zyq -e '+/(2..100..2)^2'      → 171700
  zyq -e '1..5|(_*_)'            → [1, 4, 9, 16, 25]
  zyq -e 'len(1..1000000000)'    → 1000000000
Les grandes plages ne doivent pas être matérialisées inutilement ;
démontre-le par le comportement (mémoire/temps), pas par affirmation.

SOUS-ÉTAPE 1D — QUALIFICATION
Exécution directe des fichiers .zyq, mode calculatrice sans double
affichage, gestion mémoire par instance (registre faible, récupération
des temporaires, destruction déterministe des cycles), diagnostics sur
stderr, codes de sortie conformes, programme de démonstration complet,
tests de robustesse sur entrées invalides.

DERNIERS POINTS D'AUDIT, INTÉGRÉS AU DÉVELOPPEMENT
A01 — Priorités arithmétiques : les tests S01 à S11 de la matrice
doivent être réellement exécutés avec AST vérifiés. Cas obligatoire :
a=[2,4,6] puis >a|(_*2)*2+1 → [9, 17, 25], jamais [12, 24, 36].
Le parseur garantit les priorités sans traitement particulier codé pour
les exemples du corpus. Si l'implémentation démontre qu'une correction
grammaticale est nécessaire, documente-la et synchronise immédiatement
la spécification EN et FR dans le même commit.
A02 — Vérifie en réel les productions ajoutées : break, continue,
placeholder primaire, indexation postfixée en étape de pipe
(stdin|split(_," ")[2] doit parser).
A03 — Complète progressivement les signatures encore regroupées de la
table normative, au moment de leur implémentation.
A04 — Supprime l'ancienne liste « Pure » qui contredit le tableau
normatif de classification (append mutante, last_error état du moteur,
map/filter à effets hérités).
A05 — Corrige les pipes non échappés restants dans les tableaux du
corpus et de la matrice, notamment V03, V14, V18, V19, I03, P04.
A06 — Convention des diagnostics dès le premier code : ligne et colonne
base 1, colonne en points de code Unicode, offsets UTF-8 début/fin
exclue. Complète les positions attendues en même temps que les tests.

CRITÈRES D'ACCEPTATION
- Les 46 cas du lot 1 (35 initiaux + 11 syntaxiques S01–S11) sont un
  minimum, pas un plafond. Ajoute tous les tests unitaires, d'intégration
  et de non-régression nécessaires. Conserve systématiquement les tests
  des sous-étapes précédentes.
- Exigés et rapportés avec leurs sorties réelles :
  cargo fmt --check
  cargo clippy --workspace --all-targets -- -D warnings
  cargo test --workspace
  cargo build --release
- Documente les limitations de l'environnement au lieu de déclarer
  réussis des tests non exécutés.
- Priorité matérielle : Debian Linux x86_64, puis Android/Termux ARM64
  sur Galaxy S24+ ; ARMv7 ultérieurement. Distingue compilation croisée,
  exécution réelle et validation matérielle.

ORGANISATION
Commits progressifs, propres, traçables et fonctionnels. À chaque
sous-étape, rapporte : SHA du commit, fonctionnalités réellement
implémentées, tests ajoutés, résultats effectivement obtenus, exemples
exécutés et sorties brutes, anomalies rencontrées, écarts éventuels avec
la spécification, limites restantes.

PÉRIMÈTRE ET INTERDICTIONS
- Lot 1 uniquement, sous-étapes 1A à 1D. Aucun engagement du lot 2 sans
  accord explicite de Rom.
- Aucun benchmark comparatif de performances, aucune optimisation
  prématurée, aucune VM bytecode, SIMD ou parallélisation à ce stade.
- Aucune modification de SPYK, ULPM, URAAM, Debup ou des autres projets
  Ruraam.
- Aucune fusion sur main, aucun tag, aucune release, aucune publication
  de crate.
- Aucune mutation sur le téléphone de Rom sans autorisation séparée.

Muse conserve son rôle d'architecte, coordinateur et auditeur
indépendant : tes résultats seront vérifiés directement dans le dépôt,
même lorsque tous les tests annoncés sont verts.

GO. Premier objectif : zyq -e '2+3*4' → 14.
