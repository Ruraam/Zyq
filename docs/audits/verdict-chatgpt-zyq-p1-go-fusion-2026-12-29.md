# Verdict final ChatGPT — P1 ZYQ (relayé par Rom le 2026-12-29)

« GO fusion — P1 corrigé : `0o755` indépendant de l'umask,
contrôles symlink/type/UID root/`mode & 0o022` communs aux deux
chemins ; test `umask(000)` vérifiant réellement `0755` et
échouant sur `282cacc` ; diff limité à
`crates/zyq-cli/src/main.rs`, correctif, test et rustfmt
uniquement. P2/P3 restent en réserve. »

Branche `fix/audit-correctifs-sans-bash@f445b19`, CI #87 verte.
Fusion dans `main` en attente du GO explicite de Rom ; v0.1.1 en
GO distinct ensuite.
