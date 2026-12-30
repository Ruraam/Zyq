# Verdict Muse T1 v2.5 Terminal API (2026-12-30)

Spec `spec/terminal-api-v1@4e9c518` lue en entier.
**T1 validée documentairement.** Session, self-pipe, handler
`write()` seul, restauration contexte normal, job control,
nettoyage Host, libc borné `zyq-cli` Linux : contrats complets,
testables, sans contradiction relevée.

Les cinq points §11 restants sont des preuves d'implémentation
T2 (représentation pending, pipe plein, faisabilité job control
PTY, propriété/nettoyage, signatures, payload), pas des
blocages documentaires. T2 démarrable sur GO distinct de Rom,
par tranches avec matrice §9 comme gate de fusion.
