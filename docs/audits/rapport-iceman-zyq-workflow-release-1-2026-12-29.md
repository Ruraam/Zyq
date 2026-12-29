# Rapport Iceman — workflow Release #1 ZYQ (relayé par Rom le 2026-12-29)

Push effectué sur `release/v0.1.1` : commit `db8fdc4` sur base
`e1ae5c4`, fichiers `.github/workflows/release.yml` et
`.github/release-notes.md`, tête distante vérifiée
`db8fdc4084aa7e5fa73639a0b8666e1d817d5722`.

Release #1 : **échec 3 jobs sur 3 au smoke test**, compilations
`cargo build --release --locked` réussies sur les trois cibles
natives. Cause racine : le smoke du mandat Muse appelle
`zyq --version`, option inexistante dans le CLI
(`zyq: unknown option --version`, exit 2, reproduit sur les
trois runners). Package et upload ignorés, aucun artefact,
aucune fusion/tag/release.

Correction Muse : smoke remplacé par `zyq --help` (option réelle,
`main.rs:261`) et le calcul `-e '2+3*4'` déjà présent. Push du
workflow toujours bloqué côté Muse (403 workflows), correction
à pousser par Iceman, un seul changement d'une ligne.
