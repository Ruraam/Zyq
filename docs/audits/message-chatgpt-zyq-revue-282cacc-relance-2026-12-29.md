# Message à ChatGPT — relance revue 282cacc (GO Rom 2026-12-29)

```text
ChatGPT, stop. Ta réponse précédente est hors mandat : audit de
main 0abe8d9 et propositions d'applications, alors que la revue
demandée porte sur un commit précis. Pire : tu affirmes qu'un
programme Zyq ne peut pas s'accorder lui-même des permissions,
alors que c'est faux sur le main que tu as lu — c'est exactement
le P0 que ce lot corrige. Les idées d'applications sont en
réserve, on n'en parle plus dans ce fil.

Revue indépendante, maintenant, sur ceci et rien d'autre :
Ruraam/Zyq, branche fix/audit-correctifs-sans-bash, tête 282cacc,
base main 0abe8d9. Commit snapshot contenant l'arbre final des
22 correctifs 95beb47..eea2dda de fix/zyq-full-audit, sans le
mode Bash 18b5361. Rapport : branche docs/audits-muse,
docs/audits/rapport-muse-zyq-correctifs-sans-bash-2026-12-29.md.
Preuves annoncées : 367 tests verts debug et release (311 sur
main), fmt et clippy -D warnings propres, CI #78 verte
MSRV 1.85.1 + stable.

Réponds point par point, sans rien modifier, sans proposition
d'application, sans audit général :
1. Arbre de 282cacc contre les 22 correctifs : perte, ajout ou
   écart hors adaptations déclarées (tests bash() réécrits en
   run(), helper process_output_to_value récupéré sans
   bash/bash_file/bash_available) ? Fichier et ligne.
2. P0 réellement fermé ? En-tête --allow/--allow-all sans effet
   d'octroi, --deny et manifeste restrictifs, octroi explicite
   fonctionnel. Cite le code qui le prouve.
3. zyq install : validation du nom (../ rejeté ?), liens
   symboliques, écrasement, limites restantes.
4. Toute régression ou point non prouvé, classé par gravité.
Verdict final, une ligne : GO fusion, GO avec réserves, ou
NO-GO motivé. Aucune fusion, tag ni release : Rom décidera.
```
