# Revue indépendante ChatGPT — ZYQ 282cacc (relayée par Rom le 2026-12-29)

Verdict : **NO-GO motivé**. P0 capacités fermé, 22 correctifs communs
conservés, mais P1 dans `zyq install`.

## Périmètre vérifié par ChatGPT

Dépôt `Ruraam/Zyq`, branche `fix/audit-correctifs-sans-bash`,
HEAD `282caccafb50f87c00a805590cff80a0c83777c2`, base
`0abe8d9c7dc25eacad62ffad5bda30102d7d7ff2`, rapport Muse lu,
arbres Git comparés directement.

## 1. Correspondance des 22 correctifs : PASS

92 fichiers des deux côtés, 87 identiques, 5 différents, tous
expliqués par le retrait Bash : `README.md`,
`crates/zyq-cli/tests/cli.rs`, `crates/zyq-std/src/lib.rs`,
`crates/zyq-std/tests/capabilities.rs`, `docs/test-matrix.md`.
Empreintes identiques pour `crates/zyq-cli/src/main.rs`,
`crates/zyq-core/src/interp/mod.rs`, `crates/zyq-core/src/value.rs`,
`crates/zyq-std/src/json.rs`. Adaptations contrôlées :
`cli.rs:2337-2473` et `2785-2840` (tests adaptés à `run()`),
`lib.rs:1799-1829` (`process_output_to_value`),
`lib.rs:1831-1855` (`run()` budgété). Aucune fonction
`bash`/`bash_file`/`bash_available`. Snapshot = résultat final
conservé, historique individuel non conservé.

## 2. P0 élévation de capacités : PASS, fermeture effective

`main.rs:539-550` : `apply_script_meta()` transforme `--allow` et
`--allow-all` déclarés en exigences (`required`, `required_all`),
pas en octrois. `552-560` : refus ajoutés, manifeste déclaré
seulement si l'hôte n'en fournit pas. `1105-1124` : droits depuis
`cli.allow`/`cli.allow_all`, intersection manifeste, retrait
`--deny`. `interp/mod.rs:407-416,439-447` : intersection droits
accordés / périmètre déclaré ; `469-479` : `require_capability()`
renvoie `E_CAPABILITY`. Scénarios prouvés par les 5 tests
`cli.rs:2340-2449`. Modèle de permissions changé dans le code,
pas seulement masqué par un test.

## 3. zyq install : FAIL, P1

- Validation des noms PASS (`main.rs:594-620`, tests
  `1836-1849`) : vide, `.`, `..`, `/`, `\`, NUL, préfixe `-`,
  caractères hors alphanumérique ASCII `.` `_` `-` rejetés.
- Liens symboliques PASS partiel : `ensure_safe_install_dir()`
  refuse un répertoire cible symbolique (`623-645`),
  `write_file_nofollow()` refuse un fichier cible symbolique
  (`660-673`), tests `1873-1885`, `1897-1907`. Limites P2 :
  parents non vérifiés individuellement, pas d'opérations
  relatives à un descripteur sécurisé, course possible.
- **P1 bloquant, `main.rs:647-654`** : après `create_dir_all()`,
  ni `meta.uid()` ni `meta.mode() & 0o022` ne sont vérifiés,
  alors que le chemin répertoire existant les contrôle
  (`637-643`). Avec umask 000 en root, répertoires créés en 0777,
  script remplaçable par un utilisateur local, exécuté ensuite
  par le lanceur avec ses capacités : élévation de privilèges.
  La validation post-création doit contrôler propriétaire et
  permissions et garantir un mode sûr indépendamment de l'umask.
- Écrasement : protection individuelle correcte (`660-690`,
  temporaire `create_new`, `sync_all`, `rename` atomique par
  fichier). Réserves P2 : pas de test de remplacement d'un
  fichier régulier, script + lanceur non transactionnels
  (`756-789`). P3 : temporaire abandonné possible après échec
  d'écriture/sync (`681-684`), chemins `/usr/local/...` en dur.
  Aucun test d'intégration de la commande complète.

## 4. CI

CI #78 SUCCESS, stable et MSRV 1.85.1 : format, clippy
`-D warnings`, tests debug et release, build release, 367 tests
par profil, 0 échec, 0 ignoré. Ne détecte pas le P1.

## Verdict ChatGPT

NO-GO motivé — P0 fermé, correctifs conservés, P1 install à
corriger avant fusion. Aucune modification effectuée par ChatGPT.

## Vérification Muse

Constat P1 reproduit par lecture du code local
`crates/zyq-cli/src/main.rs`, fonction `ensure_safe_install_dir` :
le chemin `NotFound` crée puis ne contrôle que lien symbolique et
type répertoire. Correctif minimal proposé à Rom : après création,
forcer le mode `0o755` puis appliquer les mêmes contrôles
propriétaire root et `mode & 0o022 == 0` que le chemin existant,
avec test ; P2/P3 en réserve hors lot sauf GO distinct.
