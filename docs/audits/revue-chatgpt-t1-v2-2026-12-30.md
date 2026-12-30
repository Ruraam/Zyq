# Revue ChatGPT T1 v2 Terminal API (relayée par Rom, 2026-12-30)

Spec lue sur GitHub, branche `spec/terminal-api-v1` à `ad80d63`,
blob `b6d5b2d`, un seul fichier. Verdict : validation suspendue,
trois blocages initiaux largement corrigés, corrections avant
figeage.

P1 : §4 annonce quatre fonctions natives, trois exposées
(`terminal_info/write/read`) — vérifié par Muse ligne 34.
P1 : `ISTRIP` non traité, bits hauts non-ASCII menacés.
P1 : touches entre deux `terminal_read()` en mode canonique
temporaire, test 20 cycles insuffisant sans injection pendant
la fenêtre.
P2 : `VMIN=0`/`VTIME=1` vs poll et deadline inférieur à 100 ms.
P2 : code diagnostic non-TTY non fixé.

Correction ChatGPT : `tcsetattr()` est async-signal-safe POSIX ;
stratégie signal reste à concevoir et tester en T2.

Recommandation : v2.1 documentaire limitée aux cinq points,
puis dernière revue indépendante. T2 non autorisée, arbitrage
libc ouvert, Zyqtop intact.
