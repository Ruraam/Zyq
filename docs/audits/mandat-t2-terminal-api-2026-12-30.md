# Mandat T2 — Zyq Terminal API, par tranches (GO Rom préparation, 2026-12-30)

Spec normative : `spec/terminal-api-v1@4e9c518` (v2.5, T1 validée
documentairement, verdict Muse `docs/audits-muse@cfdcdba`).
Base code : `main` v0.1.1 `71e7d80`. Branche d'intégration
`feat/terminal-api-t2` depuis `main`, spec fusionnée ou reprise
telle quelle, sans la réécrire.

## Tranches, arrêt et rapport entre chacune, GO distinct par tranche

### T2a — Contrats et capacités, sans terminal réel
- `Capability::Terminal` complète (enum, ALL, name, parse),
  CLI `--allow/--deny/--allow-all`, manifeste non auto-grantant,
  checker statique, reporting.
- Méthodes Host avec défauts `E_UNSUPPORTED` non paniquants,
  fixture de compilation ancien Host.
- Cinq natives `zyq-std` mappées capacité, wrappers moteur
  gate avant Host, diagnostics `E_TYPE`/`E_RANGE`/`E_UNSUPPORTED`.
- Aucune dépendance, aucun libc, aucun termios. Tests §9
  compile/capacité/arguments. CI verte exigée.

### T2b — Session Linux réelle, sans signaux job control
- `libc` uniquement `zyq-cli`, `target_os = "linux"`, module
  privé, version épinglée, lock mis à jour, MSRV respectée.
- `terminal_info` (TTY, dimensions ioctl), `terminal_write`
  exact + flush, `session_begin/end` profil termios normatif
  complet (`ISTRIP` inclus), restauration exacte, nettoyage
  Host toute sortie moteur (erreur, fuel, panic/unwind).
- `terminal_read` poll échéance monotone, vocabulaire fermé,
  ESC 50 ms, bornes 16 octets, non-ASCII déterministe.
- Tests PTY §9 hors signaux : inter-call, 20 cycles, non-TTY,
  restauration byte-à-byte. Non-Linux `E_UNSUPPORTED`.
- Aucun handler signal dans cette tranche ; limite documentée.

### T2c — Signaux et job control
- Self-pipe, handlers `write()` seul, pas de `SA_RESTART`,
  pending signal-safe prouvé, pipe plein, coalescence.
- Terminaison : restauration contexte normal, retransmission.
- `SIGTSTP/TTIN/TTOU` : restauration, stop, `SIGCONT`,
  réapplication ; faisabilité PTY prouvée ou garantie réduite
  explicitement sur arbitrage Rom.
- Masquage setup/teardown, cycle de vie descripteurs,
  mono-thread garanti ou design process-wide revu.
- Matrice §9 complète verte avant toute fusion.

## Interdits permanents
- Zyqtop modifié avant T2 qualifiée et GO distinct.
- Framework terminal, FFI manuel, libc hors `zyq-cli` Linux.
- Fusion, tag, release sans GO distinct de Rom.
- Présenter un test non exécuté comme passé ; rapports avec
  compteurs réels, CI, limites honnêtes.

## Rapport par tranche
Branche/tête, diff résumé, tests ajoutés et compteurs, CI,
écarts spec éventuels nommés avant correction, arrêt.
