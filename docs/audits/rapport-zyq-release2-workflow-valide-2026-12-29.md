# ZYQ workflow Release #2 validé (2026-12-29)

Correctif smoke poussé par Iceman : `a1b32bd` sur `db8fdc4`,
une ligne `--version` -> `--help` dans
`.github/workflows/release.yml`, tête distante vérifiée.

Release #2 (run 52605354306) : **SUCCESS, 3/3 jobs**, vérifié
par Muse. Artefacts Actions : aarch64-gnu 656 Ko
(`2debd655...`), aarch64-musl 718 Ko (`6a7fba72...`),
x86_64-musl 743 Ko (`fdd021eb...`), tailles ZIP. Job publish
skipped hors tag, conforme. Aucune fusion, tag ni release.

Suite sur GO Rom : README v0.1.1, fusion `release/v0.1.1` dans
`main`, CI main verte, tag annoté `v0.1.1`, publication
automatique par le workflow avec `SHA256SUMS`.
