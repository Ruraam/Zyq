# Revue ChatGPT T2 NO-GO et correctifs Muse (2026-12-30)

Revue `f5d7f2f` : NO-GO fusion, 5 P1 (exit() sans nettoyage,
réapplication absorbée, restauration ignorée, pipe plein,
pas de safe point CPU-bound), P2 masquage/priorité/CI/job
control, aucun P0. Constats confirmés par Muse au code.

Correctifs poussés `feat/terminal-api-t2@ce4090b` :
- `drop(engine)` avant `process::exit`, restauration prouvée
  PTY (exit 3, termios identique).
- Masque pending atomique signal-safe avant write pipe,
  pipe plein ne perd plus d'interruption.
- Restauration/réapplication en `E_IO` propagé.
- Safe points moteur tous les 1024 pas via
  `Host::poll_interrupt` défaut None ; SIGTERM CPU-bound
  prouvé PTY (tué par signal 15, termios restauré).
- Masquage signaux setup/teardown, priorité signaux avant
  touches en attente.
375 tests locaux, clippy propre. Restent : CI GitHub absente
sur pushes snapshot API (déclencher via PR), suspension
réelle shell non prouvée, matrice PTY à compléter.
