# Rapport Muse — ZYQ correctifs sans Bash, exécution directe (2026-12-29)

GO de Rom le 2026-12-29 après l'arrêt technique ChatGPT
(`rapport-chatgpt-zyq-correctifs-sans-bash-2026-12-29.md`) :
extraction directe par Muse, cherry-pick, tests, push de la branche,
arrêt avant fusion.

## Résultat

- Branche distante `fix/audit-correctifs-sans-bash` créée depuis
  `main` `0abe8d9`, tête `282cacc` :
  « fix(audit): 22 correctifs sans mode Bash (extraction
  95beb47..eea2dda) ».
- Extraction locale par cherry-pick des 22 commits
  `95beb47..eea2dda` de `fix/zyq-full-audit`, sans `18b5361`
  (mode Bash). Push Git direct indisponible dans l'environnement
  Muse : la branche distante porte donc un commit snapshot unique
  contenant l'arbre final exact (17 fichiers), pas les 23 commits
  locaux. La provenance commit par commit est ci-dessous.
- `main`, `fix/zyq-full-audit` et les branches Bash inchangées.
  Aucune fusion, tag, release ni bump de version.

## Commits repris, dans l'ordre (source -> local)

1. `95beb47` fix(security): harden capability policy, install, and process groups -> `55dab5d`
2. `147d18a` fix(core): harden RangeVal, lexical check captures, and dict build cost -> `899eef6`
3. `7f255ad` fix(core): tighten memory accounting and native budgets -> `2602af6`
4. `1f55838` fix(core): wire buffer limits and add pre-read size guard -> `8fc689b`
5. `1e09a33` fix(core): harden RangeVal API and account std string allocations -> `b4256bf`
6. `ca68c29` fix(core): encapsulate RangeVal fields behind validated constructor -> `4001ae7`
7. `fb23df2` fix(core): encapsulate ListObj DictObj and StreamCore fields -> `7cfadcd`
8. `a3912ee` fix(core): migrate selected string paths to checked allocations -> `aed1d0c`
9. `ab526e2` fix(core): budget formatting and migrate remaining stream string path -> `7d58b0c`
10. `eb11a6b` test(core): cover formatting budgets and post-error engine reuse -> `9cd8401`
11. `968956b` fix(core): enforce engine budgets during process waits -> `81c252c`
12. `874e291` fix(cli): bound process reap and reader lifecycle on interruption -> `38c4762`
13. `c4d08a4` fix(cli): centralize bounded process cleanup paths -> `2165e52`
14. `df38e73` fix(cli): make post-spawn cleanup single-path and explicit -> `9106f0d`
15. `c845700` docs(cli): fix obsolete wait_with_timeout cleanup comment -> `1444da4`
16. `5c19309` fix(std): budget-check direct collection copy transforms -> `d068033`
17. `08fbdb8` fix(std): checkpoint drop-skip and tighten string pre-hints -> `4f75ae2`
18. `1fdce9a` test(std): make drop-skip deadline proof robust -> `3d1e76c`
19. `de51e15` fix(std): budget-check list map/filter traversals -> `8512dfc`
20. `0e8ac17` test(cli): stabilize deadline formatting interruption test -> `0553b93`
21. `6b3a851` test(cli): stabilize drop-skip deadline reuse test for release -> `150d965`
22. `eea2dda` fix(std): budget group_by inner scans and growth -> `bd00861`

Plus un commit d'adaptation local `dfbabc8` :
« test(cli): adapt deadline process tests to run() without Bash mode ».

## Adaptations sans Bash

1. `crates/zyq-cli/tests/cli.rs`, conflit sur `95beb47` : les tests
   du mode Bash sont abandonnés ; les 6 tests sécurité du même
   commit sont conservés et réécrits de `bash("echo hi")` vers
   `run(["printf","hi"])` (`script_header_cannot_self_grant_process_run`,
   `script_header_allow_all_cannot_self_grant`,
   `explicit_allow_grants_process_run`,
   `deny_process_run_wins_over_allow_all_and_header`,
   `manifest_restriction_prevents_privilege_elevation`,
   `run_timeout_kills_descendant_holding_pipes` via
   `run(["sh","-c","sleep 999 >&1 & exit 0"])`).
2. `crates/zyq-std/src/lib.rs`, conflit sur `7f255ad` : le helper
   `process_output_to_value` (introduit par le commit Bash) est
   récupéré, le `run()` budgété est conservé,
   `bash`/`bash_file`/`bash_available` ne sont pas repris.
3. Tests deadline des commits ultérieurs adaptés à `run()` :
   `deadline_interrupts_run_process` (sleep direct + script sh) et
   `deadline_kills_descendant_holding_pipes` via `sh -c`.
4. Vérification finale : aucune occurrence de `bash(`, `bash_file`
   ou `bash_available` dans `crates/` ; README et spécifications
   inchangés par l'extraction.

## Preuves

- Base `main` avant extraction : 311 tests verts.
- Après extraction, toolchain locale stable 1.99.1 :
  `cargo fmt --all -- --check` OK,
  `cargo clippy --workspace --all-targets -- -D warnings` OK,
  `cargo test --workspace` : **367 verts, 0 échec, 0 ignoré**,
  `cargo test --workspace --release` : **367 verts, 0 échec**.
- P0 prouvé par test : `script_header_allow_all_cannot_self_grant`
  et `script_header_cannot_self_grant_process_run` verts
  (E_CAPABILITY sans octroi utilisateur) ;
  `explicit_allow_grants_process_run`,
  `deny_process_run_wins_over_allow_all_and_header` et
  `manifest_restriction_prevents_privilege_elevation` verts.
- `zyq install` : `validate_install_name` rejette `../payload`,
  `..`, `.`, `foo/../bar`, chemins absolus et séparateurs
  (`install_name_rejects_traversal` et voisins verts) ;
  `ensure_safe_install_dir` refuse les répertoires et cibles en
  lien symbolique. Limite restante : chemins toujours codés en
  dur `/usr/local/...`, pas d'installation utilisateur ni de
  désinstallation (refonte spécifiée sur
  `docs/install-script-redesign`, hors lot).
- CI GitHub : run #78 sur `282cacc`, **Success en 1 min 29**
  (MSRV 1.85.1 + stable ; seules annotations : dépréciation
  Node.js 20 de `actions/checkout@v4`).

## Limites

- La branche distante est un snapshot en un commit : l'historique
  fin des 22 correctifs reste sur `fix/zyq-full-audit` et dans ce
  rapport.
- Tests locaux sur stable 1.99.1 uniquement ; la MSRV 1.85.1 est
  couverte par la CI, pas en local.
- Aucune qualification matérielle rejouée (S24+, i7-860) : ce lot
  ne change ni les interfaces gelées ni le périmètre v0.1.

## Suite proposée

Revue indépendante ChatGPT sur `282cacc` (règle Rom : deuxième
message toujours à ChatGPT après le rapport de l'exécutant local),
puis GO distinct de Rom pour fusion, puis `v0.1.1` en GO distinct.

```text
ChatGPT, revue indépendante ZYQ, GO de Rom. Tu avais fait le
préflight PASS puis un arrêt technique faute d'environnement Git
local ; Muse a exécuté l'extraction directement.

À relire : Ruraam/Zyq, branche fix/audit-correctifs-sans-bash,
tête 282cacc, base main 0abe8d9. Un commit snapshot contenant
l'arbre final des 22 correctifs 95beb47..eea2dda de
fix/zyq-full-audit, sans le mode Bash 18b5361.
Rapport complet : branche docs/audits-muse,
docs/audits/rapport-muse-zyq-correctifs-sans-bash-2026-12-29.md.

Preuves annoncées : 367 tests verts debug et release (311 sur
main), fmt et clippy -D warnings propres, P0 prouvé par
script_header_allow_all_cannot_self_grant (E_CAPABILITY),
install_name_rejects_traversal vert, aucune trace de bash(),
bash_file ou bash_available dans crates/.

Revue demandée, sans rien modifier :
1. L'arbre de 282cacc correspond-il aux 22 correctifs, sans
   perte ni ajout hors adaptations déclarées (tests réécrits de
   bash() vers run(), helper process_output_to_value récupéré) ?
2. Le P0 est-il réellement fermé : en-tête --allow/--allow-all
   sans effet d'octroi, --deny et manifeste restrictifs, octroi
   explicite fonctionnel ?
3. zyq install : validation du nom, liens symboliques,
   écrasement — limites restantes ?
4. Tout écart, régression ou point non prouvé, classé par
   gravité, avec fichier et ligne.
Verdict attendu : GO fusion, GO avec réserves, ou NO-GO motivé.
Aucune fusion, tag ni release : Rom décidera.
```
