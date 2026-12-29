# Analyse du dépôt Ruraam/Zyq — 2026-12-29

Analyse demandée par Rom le 2026-12-29. Lecture seule : état GitHub lu le
2026-12-29, `main` à `0abe8d9` (2026-12-25), tag `v0.1.0` à `0883c4d`,
aucune issue ni PR ouverte. La suite de tests n'a pas été ré-exécutée dans
cette analyse ; les compteurs ci-dessous sont ceux déclarés par le dépôt.

## État réel

- Dépôt public, MIT, 1 étoile, aucun fork, dernier push le 2026-12-25.
- `v0.1.0` est publié (tag `0883c4d`) avec trois binaires Linux
  (ARM64 GNU, ARM64 musl, x86-64 musl) et SHA-256 dans la release.
- `main` est 6 commits après le tag : badges, `install.sh`, commande
  `zyq install` et en-têtes de capacités dans les scripts
  (`10c4fa5`). La version Cargo reste `0.1.0` : `main` n'est donc plus
  le code des binaires publiés sous ce numéro.
- 24 branches distantes, dont beaucoup de lots déjà fusionnés non
  supprimés, et trois branches de travail non fusionnées :
  `fix/zyq-full-audit` (22 commits devant `main`, tête `eea2dda`,
  2026-12-25 23:24 UTC), `feat/bash-compat-mode-mainline` (`18b5361`)
  et `docs/install-script-redesign` (`d553c21`). `feat/lot2-ssa`
  (`a5dd288`) porte le L1+L2 SSA du self-hosting, hors `main`.

## Ce qui est solide

- Architecture propre en 3 crates sans cycle : `zyq-core` (aucune E/S
  implicite), `zyq-std`, `zyq-cli`. Zéro dépendance externe, aucun
  `unsafe` déclaré, MSRV 1.85.1 épinglée dans Cargo et la CI.
- Sémantique stricte et honnête : débordements vérifiés, flux paresseux
  sans matérialisation, diagnostics structurés avec spans, `expand` et
  `check` qui n'exécutent rien et ne promettent pas ce qu'ils ne
  prouvent pas.
- Limites d'exécution réelles : fuel, deadline, mémoire, profondeur,
  timeout de processus, sortie de processus plafonnée à 1 Mio par canal,
  lignes de flux plafonnées à 8 Mio.
- Modèle de capacités bien conçu à l'origine : refus par défaut,
  `--deny` gagne toujours, un manifeste ne peut que restreindre.
- Qualification présentée honnêtement dans le README : PRoot 7/7,
  UML 5/7, x86-64 seulement sous QEMU, Bionic et i7-860 non qualifiés.
  Aucune promesse de performance non mesurée.
- CI sobre : fmt, clippy `-D warnings`, tests debug et release, sur
  MSRV et stable. 311 tests déclarés.

## Constats, par gravité

### P0 — Un script peut s'accorder ses propres capacités sur `main`

`crates/zyq-cli/src/main.rs`, `parse_script_meta` / `apply_script_meta`
(commit `10c4fa5`) : un en-tête `# zyq: --allow-all` ou
`# zyq: --allow fs.read,process.run` dans le fichier `.zyq` est appliqué
automatiquement à l'exécution. Un script téléchargé puis lancé avec
`zyq script.zyq` obtient donc toutes les capacités sans que
l'utilisateur les accorde. Cela contredit frontalement le README
(« A script can never grant itself permissions ») et le principe du
manifeste qui ne peut que restreindre. `--deny` explicite et manifeste
restreignent encore, mais par défaut la protection tombe.
Le commit `95beb47` de `fix/zyq-full-audit`
(« harden capability policy, install, and process groups ») semble
traiter ce point, mais il n'est pas fusionné et son contenu n'a pas été
relu ligne à ligne dans cette analyse.

### P1 — Les correctifs existent mais sont bloqués derrière une fonctionnalité non arbitrée

`fix/zyq-full-audit` contient 22 commits : durcissement sécurité,
budgets mémoire/formatage/processus, encapsulation des types, tests de
deadline stabilisés. Mais sa base est `18b5361`
« Add Bash compatibility mode on current mainline » : fusionner les
correctifs fusionne aussi le mode compatibilité Bash
(`bash`, `bash_file`, `bash_available`), qui n'apparaît dans aucun
arbitrage connu et va contre le positionnement « pas un remplacement
de shell, processus sans shell ». Décision à prendre : GO explicite
Bash, ou extraction des seuls correctifs sur une branche propre.

### P1 — `zyq install` écrit en dur dans `/usr/local`, nom non assaini

`run_install` : chemins codés en dur `/usr/local/share/zyq/apps` et
`/usr/local/bin` (donc root en pratique, pas d'installation
utilisateur), nom de commande utilisé tel quel dans les chemins sans
validation (un nom contenant `../` sort des répertoires prévus),
écrasement silencieux d'une commande existante, pas de désinstallation
ni de liste, et le `.zyq` installé dans `share/zyq/apps` n'est pas
celui exécuté (le wrapper dans `bin` duplique la source). La branche
`docs/install-script-redesign` spécifie une refonte, non fusionnée.

### P2 — Dérive documentaire

`docs/roadmap.md` décrit encore la phase 1, `docs/phase-2-roadmap.md`
est la proposition du 2026-12-23, et les spécifications existent en
plusieurs générations EN/FR (0c, 0c-bis, consolidée, 2b) plus un
dossier `history/` qui duplique une partie. Le README est à jour et
bon ; le reste ne dit plus quelle est la source normative unique ni
où en est le self-hosting (L1+L2 SSA sur branche, phases 2.x sur
`docs/audits-muse`, rien dans le README).

### P2 — CI et release

CI uniquement Ubuntu x86-64 : ni ARM64, ni musl, alors que ce sont les
binaires publiés. Aucun workflow de release : les binaires v0.1.0 sont
produits hors CI, provenance déclarée dans la release mais non
reproductible par le dépôt. `actions/checkout@v4` non épinglé par SHA.

### P3 — Hygiène

24 branches dont les lots fusionnés ; un seul exemple
(`examples/demo.zyq`) ; topics GitHub avec une coquille
(`fonctional-programming`).

## Recommandation

1. Arbitrer le mode Bash, puis fusionner les correctifs de
   `fix/zyq-full-audit` (avec ou sans Bash selon l'arbitrage) après
   relecture Muse + ChatGPT sur le commit final, comme d'habitude.
   Tant que ce n'est pas fait, `main` public contient la faille P0.
2. Bump de version dès que `main` diverge du tag, ou tag `v0.1.1`
   après fusion des correctifs : ne jamais laisser `0.1.0` désigner
   deux codes différents.
3. Qualifier i7-860 (x86-64 natif) : c'est le trou de qualification
   le plus visible, et Debup consomme déjà ZYQ en réel.
4. Nettoyer les branches fusionnées et ramener la documentation à
   une source normative unique, self-hosting inclus.
