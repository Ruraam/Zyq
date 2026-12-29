# Message à ChatGPT — ZYQ correctifs seuls, sans Bash (GO Rom 2026-12-29)

```text
ChatGPT, GO de Rom : ZYQ, extraction des correctifs d'audit seuls,
SANS le mode compatibilité Bash. Un seul lot, arrêt avant fusion.

État vérifié le 2026-12-29 (analyse Muse docs/audits-muse@d2aaa46) :
- main = 0abe8d9c7dc25eacad62ffad5bda30102d7d7ff2
- fix/zyq-full-audit = eea2dda704e859d3ff3529b4776514ba18188295,
  23 commits devant main : 18b5361 (mode Bash) puis 22 correctifs
  de 95beb47 à eea2dda.
- P0 sur main : un en-tête « # zyq: --allow-all » (ou --allow ...)
  dans un script .zyq s'accorde automatiquement les capacités à
  l'exécution (parse_script_meta / apply_script_meta,
  crates/zyq-cli/src/main.rs), contre le principe du README :
  un script ne peut jamais s'accorder de permissions.

Préflight, avant tout travail : revérifie les deux têtes ci-dessus.
Si main ou fix/zyq-full-audit a bougé, arrête et rapporte, ne pars
pas d'un autre état en silence.

Travail demandé :
1. Nouvelle branche fix/audit-correctifs-sans-bash depuis main
   0abe8d9. Ne touche ni à main, ni à fix/zyq-full-audit, ni aux
   branches Bash : elles restent en réserve, rien n'est supprimé.
2. Reprends les 22 commits correctifs 95beb47..eea2dda
   (cherry-pick ou équivalent), SANS 18b5361. Aucune trace du mode
   Bash dans le résultat : pas de bash, bash_file, bash_available,
   ni code, ni tests, ni documentation les mentionnant comme
   fonctionnalité.
3. Là où un correctif touchait du code Bash (notamment 95beb47,
   durcissement capacités/install/processus), adapte le correctif
   au code sans Bash et liste chaque adaptation dans ton rapport :
   fichier, ce qui a été retiré ou réécrit, pourquoi le correctif
   reste entier. Si un correctif est inséparable du mode Bash,
   arrête-toi sur ce point et rapporte-le au lieu d'improviser.
4. Preuve P0 obligatoire, par test automatisé dans la suite :
   un script avec « # zyq: --allow-all » et un script avec
   « # zyq: --allow fs.read,process.run », lancés sans --allow en
   ligne de commande, n'obtiennent aucune capacité
   (E_CAPABILITY). --deny gagne toujours, un manifeste ne peut
   que restreindre, et l'octroi explicite par l'utilisateur en
   ligne de commande continue de fonctionner.
5. Rapporte explicitement ce que 95beb47 fait pour zyq install
   (validation du nom de commande, écrasement, chemins) et prouve
   par test qu'un nom contenant « ../ » est rejeté si le correctif
   le couvre ; sinon dis-le comme limite restante, sans l'ajouter
   de ta propre initiative hors des 22 commits.
6. Pousse la branche, laisse la CI tourner (fmt, clippy
   -D warnings, tests debug et release, MSRV 1.85.1 et stable),
   et rapporte le numéro de run et son verdict. Corrige en lot
   groupé si elle rougit, pas commit par commit en silence.

Interdits : aucune fusion dans main, aucun tag, aucune release,
aucun bump de version (v0.1.1 sera un GO distinct après fusion),
aucune fonctionnalité nouvelle, pas de refonte install au-delà des
22 commits, pas de nettoyage de branches, pas de documentation
hors ce que les correctifs exigent.

Rapport attendu, honnête et complet :
- tête de branche finale et liste des commits repris, dans l'ordre ;
- adaptations liées au retrait de Bash, point par point ;
- preuve P0 (nom du test, sortie) et état zyq install ;
- nombre réel de tests avant/après, CI (run, verdict) ;
- limites restantes et tout correctif non repris, avec raison.
Arrêt là : Rom décidera de la fusion après relecture croisée.
```
