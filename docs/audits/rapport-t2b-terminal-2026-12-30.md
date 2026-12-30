# Rapport T2b Terminal API (Muse, GO Rom, 2026-12-30)

ChatGPT bloqué sans environnement Rust, aucun faux PASS.
Muse exécute : branche `feat/terminal-api-t2@504e0f6`.
`libc 0.2.192` uniquement `zyq-cli` Linux (+ dev-dep tests),
module privé `terminal.rs`, profil termios normatif complet
ISTRIP inclus, poll échéance monotone, ESC 50 ms borné,
vocabulaire fermé, restauration exacte, Drop coordinateur
en nettoyage Host, non-Linux E_UNSUPPORTED.
Test PTY réel : q/up/none/done, termios restauré identique.
374 tests debug et release locaux, clippy -D warnings propre.
Test T2a mis à jour aux nouveaux comportements réels.
Limite : aucun handler signal, restauration sur terminaison
par signal non garantie avant T2c. CI à confirmer sur 504e0f6.
