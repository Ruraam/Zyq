# Rapport ChatGPT — correctif P1 install ZYQ (relayé par Rom le 2026-12-29)

Branche `fix/audit-correctifs-sans-bash`, commits `e357246`
(correctif + test) puis `f445b19` (rustfmt seul, après échec
format CI #86), tête `f445b19d2659ac47ecb36b0866ca9bc4405cbee7`.
CI #87 en cours au moment du rapport ChatGPT, format/clippy/tests
debug PASS sur 1.85.1 et stable, release en cours.

Correctif, uniquement `crates/zyq-cli/src/main.rs` : factorisation
du contrôle des répertoires, création suivie d'un chmod 0755
indépendant de l'umask, contrôle après création (symlink, type,
UID attendu, pas d'écriture groupe/monde), production toujours
`expected_uid = 0`, test sous `umask(000)` avec couture CI
non-root. Aucun Bash, P2/P3, fusion, tag ni release.

## Vérification Muse

- Tête distante relue : `f445b19` sur `e357246` sur `282cacc`.
- Diff `282cacc..f445b19` : un seul fichier,
  `crates/zyq-cli/src/main.rs`, +66/-29.
- Code relu : `validate_safe_install_dir(path, expected_uid)`
  appliqué aux deux chemins ; création puis
  `set_permissions(0o755)` puis validation complète ;
  `ensure_safe_install_dir` impose uid 0. `run_install` sécurise
  successivement `/usr/local/share/zyq`, le répertoire apps et
  le répertoire bin, donc chaque niveau créé est chmodé.
- Test `ensure_safe_install_dir_created_mode_ignores_permissive_umask`
  présent, mode final asserté `0o755` sous umask 000.
- CI #87 vérifiée par Muse après le rapport : **Success en
  1 min 50** sur `f445b19` (run 52596450708), MSRV 1.85.1 et
  stable, seules annotations dépréciation Node 20.
- Réserve mineure : le test utilise `unsafe extern "C"` pour
  `umask`/`getuid`, cantonné au module de tests ; le code de
  production reste sans unsafe ajouté.

Verdict Muse : P1 fermé, branche fusionnable sur GO de Rom.
Fusion, puis v0.1.1, restent des GO distincts.
