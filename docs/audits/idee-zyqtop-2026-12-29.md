# Idée ZYQTOP (2026-12-29, relayée par Rom depuis ChatGPT)

Moniteur système type htop/btop écrit en Zyq. Vérification Muse
sur le code v0.1.1 (`71e7d80`) :

Faisable dès maintenant en 100 % Zyq, capacités `fs.read` :
lire `/proc/stat`, `/proc/meminfo`, `/proc/loadavg`, lister
`/proc` (`list_dir`), lire `/proc/<pid>/stat` et `status`
(`read`/`lines`), trier (`sort_by`), afficher en ANSI via
`print`. Un snapshot type `top -bn1` ou un rafraîchissement
borné N fois est réaliste.

Manques précis pour l'interactif temps réel :
1. Aucun `sleep` ni horloge dans la stdlib : pas d'intervalle
   de rafraîchissement propre, pas de calcul CPU% entre deux
   échantillons datés (contournable en comptant les jiffies
   entre deux lectures, sans durée réelle).
2. Aucun clavier non bloquant ni mode raw terminal : pas de
   touches tri/recherche/quit pendant la boucle.
3. Fuel : une boucle infinie épuise le fuel par défaut ;
   `--fuel` énorme est un bricolage, pas un mode daemon.
4. Aucun signal natif : tuer un processus exigerait `run`
   (capacité `process.run`), contraire à l'esprit capacités
   minimales.

Conclusion : MVP snapshot d'abord, ou petit lot stdlib
`sleep`/`time` arbitré par Rom avant l'interactif. Aucun
lancement sans GO.
