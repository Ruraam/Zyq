D4-bis — audit indépendant reçu et vérifié, deux arbitrages avant
fusion, sur feat/consolidation-d4-cli (head 2fe6481). Les 307 tests
sont conservés ; chaque correctif ajoute sa non-régression.

A. run() et descendants : ne pas joindre les lecteurs sur timeout,
run() rend E_TIMEOUT immédiatement même si un descendant garde les
pipes ouverts (preuve : retour en 3,003 s au lieu de 0,1 s).
Test dédié descendant gardant les pipes.

B. REPL : budget par saisie, pas budget de session. --deadline et
--fuel réinitialisés à chaque commande du REPL. Test REPL dédié.

Mineurs : checked_add sur Instant (wait_with_timeout et
set_deadline_after), parse_u64 chiffres ASCII stricts, tests
négatifs/overflow u64/--fuel 0/--deadline 0/script .zyq, matrice
de tests mise à jour pour D2-D4. Limite --memory approximative non
préventive documentée.

Critères inchangés : cinq commandes Cargo, EN/FR, rapport,
qualification ARM64/x86-64, ARMv7 non qualifié, audit Muse,
fusion après validation de Rom. D5-D6 non engagés.
