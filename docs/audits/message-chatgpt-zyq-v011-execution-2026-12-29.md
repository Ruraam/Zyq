# Message à ChatGPT — exécution ZYQ v0.1.1 (GO Rom 2026-12-29)

```text
ChatGPT, GO de Rom : exécute la v0.1.1 ZYQ selon le plan
docs/audits-muse, docs/audits/plan-zyq-v011-2026-12-29.md.
Base main 5797f22, CI main #92 verte. Notes de release en
anglais déjà rédigées dans le plan, à utiliser telles quelles
sauf tailles et SHA réels.

Séquence complète, dans l'ordre :
1. Branche release/v0.1.1 depuis main. Bump Cargo.toml
   workspace 0.1.0 -> 0.1.1, Cargo.lock régénéré, aucun autre
   changement de code. Push, CI verte rapportée.
2. Binaires release depuis ce commit, mêmes cibles que
   v0.1.0 : zyq-v0.1.1-aarch64-unknown-linux-gnu,
   zyq-v0.1.1-aarch64-unknown-linux-musl,
   zyq-v0.1.1-x86_64-unknown-linux-musl. SHA256SUMS, tailles
   réelles, smoke test --version et calcul simple sur chaque
   binaire exécutable dans ton environnement, limites
   déclarées pour les autres. Si une cible est impossible à
   construire proprement, arrête-toi et rapporte, ne publie
   pas une release incomplète en silence.
3. README : badge, liens release et tableau binaires en
   v0.1.1 avec tailles réelles, vitrine 100 % anglais.
   Push, CI verte.
4. Fusion release/v0.1.1 dans main, CI main verte vérifiée,
   hash de fusion rapporté.
5. Tag annoté v0.1.1 sur le commit de fusion, push du tag,
   vérification distante du pointage.
6. Release GitHub v0.1.1, notes anglaises du plan, binaires
   et SHA256SUMS attachés, liens de téléchargement vérifiés
   après publication.

Interdits : fonctionnalité nouvelle, mode Bash, nettoyage de
branches, interfaces modifiées, P2/P3 install. Rapport final :
hashes, numéros et verdicts CI, tailles et SHA-256 des
binaires, liens tag et release, limites restantes.
```
