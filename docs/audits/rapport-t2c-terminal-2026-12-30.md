# Rapport T2c Terminal API (Muse, GO Rom, 2026-12-30)

Branche `feat/terminal-api-t2@f5d7f2f`. Self-pipe non bloquant
close-on-exec, handlers SIGINT/TERM/HUP/QUIT/TSTP/TTIN/TTOU
`write()` seul errno préservé, pas de SA_RESTART, poll
stdin+pipe, restauration contexte normal puis retransmission
avec disposition précédente, job control restauration avant
stop, réinstallation handler et réapplication profil après
SIGCONT, deadline étendu de la durée de suspension,
dispositions restaurées avant fermeture du pipe.
Preuves PTY : SIGINT tue par signal 2, termios restauré
(test automatisé) ; SIGTSTP en groupe orphelin : chemin
handler exercé, session continue q/up/done, termios restauré
(le noyau écarte le stop d'un groupe orphelin ; suspension
réelle sous shell job control non prouvée ici).
375 tests debug locaux, clippy propre. Limite : script
CPU-bound sans terminal_read diffère la terminaison.
CI à confirmer, fusion sur GO distinct.
