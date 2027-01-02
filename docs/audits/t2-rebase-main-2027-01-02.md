# ZYQ T2 — synchronisation sur main actuel (2027-01-02)

GO Rom : « GO rebaser T2 sur main actuel + CI ».

## État avant
- `feat/terminal-api-t2@6a19c6a`, CI #154 verte (stable + 1.85.1), PR draft #20, non fusionnée.
- `main@b02aa4e` : +6 commits depuis v0.1.1 (sha256, sha256_file, atomic_replace_if_hash, fs.atomic_write), divergence 11/6.
- Constat : `main` CI #166 rouge — `rust-version = "1.89.0"` mais matrice CI encore `1.85.1`.

## Fait
- Merge de `origin/main` dans la branche T2 (arbre équivalent rebase, push snapshot API).
- Conflits union résolus : exports `lib.rs` (AtomicReplaceResult + TerminalInfo), codes `E_UNSUPPORTED` + `E_NOT_FOUND`, `mod terminal` + compteur atomique ; `Capability::ALL` 7 → 8.
- Correctif clippy 1.89 sur code main : `.truncate(false)` explicite sur le fichier verrou atomic.
- Preuves locales : fmt OK, clippy `-D warnings` OK en 1.89.0, **391 tests verts en 1.89.0** (et stable).
- Pushé : `feat/terminal-api-t2@5a856da` (14 fichiers).

## Bloqué
- `.github/workflows/ci.yml` : matrice `1.85.1` → `1.89.0` préparée localement, push refusé 403 (intégration sans droit workflows). Sans ce correctif, le job 1.85.1 de la CI échouera sur `rust-version`.
- Micro-tâche Iceman : sur `feat/terminal-api-t2`, remplacer `toolchain: ["1.85.1", "stable"]` par `toolchain: ["1.89.0", "stable"]` dans `.github/workflows/ci.yml`, commit, push, rapporter le hash. Rien d'autre.

## Restent
- CI verte sur la tête synchronisée après correctif workflow.
- Démonstration interactive Ctrl-Z → fg sous vrai shell.
- Fusion uniquement sur GO distinct de Rom. ZYQTOP snapshot toujours sans rapport.

## Suite (2027-01-02 après-midi)
- Iceman a poussé le correctif workflow `6cfc65e` (1 ligne), CI #169 rouge : clippy stable (1.101) `manual_is_multiple_of` sur code main, job 1.89 annulé fail-fast. Rapport Iceman conforme, aucune correction hors mandat.
- Muse a corrigé : `is_multiple_of` (10 occurrences) + `as_chunks` sha256, clippy vert stable et 1.89, 391 tests verts, push `0c7b5f9`.
- **CI #170 verte, stable + 1.89.0** (run 53313550169, 1m56).
- Restent : démo Ctrl-Z → fg par Iceman (étape 6 non exécutée, CI alors rouge), fusion sur GO distinct de Rom.

## Démo Ctrl-Z Iceman (2027-01-02) — bug réel trouvé et corrigé
- Iceman, PTY + bash interactif job control sur `0c7b5f9` : suspension réelle (`[1]+ Stopped`, shell utilisable) mais `E_IO: terminal restore failed: Interrupted system call (os error 4)` sur `terminal_read`, processus mort avant `fg` (`job has terminated`, Exit 1). Aucun fichier modifié par Iceman.
- Cause : `tcsetattr` de restauration interrompu par EINTR (signal géré livré à un autre thread), erreur propagée au lieu de réessayer.
- Correctif Muse `bf614fd` : `tcsetattr_retry` sur tous les sites (begin/end/apply/restore), réessai uniquement sur EINTR.
- Preuve locale même protocole PTY+bash -i : `SESSION PRETE` → Ctrl-Z → `[1]+ Stopped` → `echo SHELL_ALIVE` OK → `fg` → touches `q`, `z` lues → `done` → shell normal. 391 tests verts, clippy propre.
- CI sur `bf614fd` en cours au moment de l'archivage. Fusion toujours sur GO distinct.

## Fusion (2027-01-02, GO Rom)
- CI #172 verte sur `bf614fd` (stable + 1.89.0, run 53314870213).
- Merge PR #20 refusé 405 (historique snapshot sans parents de merge, conflits apparents).
- Fusion par arbre : `main@9668819`, 18 fichiers, arbre identique à la branche sauf `.github/workflows/ci.yml` (matrice + smoke installer propre à main) et mode `install.sh` conservé exécutable.
- PR #20 commentée et fermée.
- Reste : ligne matrice `1.85.1` → `1.89.0` dans le `ci.yml` de `main`, push Iceman (403 workflows Muse), sinon CI main rouge sur ce job. Le smoke installer de main doit être conservé.

## Lot sleep + horloge + ZYQTOP (2027-01-02, GO Rom)
- Iceman a poussé la matrice CI main (`ccff7f5`).
- Branche `feat/time-zyqtop@ca1506d` : `sleep_ms` (tranches 10 ms, deadline/fuel/signaux honorés), `monotonic_ms` (origine OnceLock, jamais en arrière), aucun des deux sous capacité ; échappement `\e` ajouté au lexer (absent, nécessaire aux séquences ANSI) ; 3 tests temps, 394 tests verts, clippy propre.
- `examples/zyqtop.zyq` 100 % ZYQ : CPU global et par processus entre échantillons, mémoire, load, tri m/c/p, q pour quitter, `--plain`, `--limit N`, parsing `comm` dernière parenthèse. Prouvé : `--plain` réel, refus `E_CAPABILITY` sans octroi, interactif PTY (frame, touche c, q sortie 0).
- **CI #178 verte stable + 1.89.0.** Fusion sur GO distinct.
