# ZYQ — réserve stdlib v0.1 / lot 4+ (Rom, 2026-12-23)

Liste de Rom mise en réserve documentée. Aucun lancement, aucune
transmission à SubQ sans validation de Rom. Triée par Muse contre le
binaire lot 3-bis (f164fe7) le 2026-12-23.

## Déjà présentes (vérifiées par exécution)

Chaînes : split, join, trim, contains, starts_with, ends_with,
replace, upper, lower, len(str) en points de code.
Collections : sort, unique, reverse, group_by, take, drop, first,
last, count.
Fichiers : read, write (non atomique, documenté), lines (flux
paresseux), list_dir.
Math : min/max sur collection, abs, floor, ceil, round, sqrt, sum,
product.
Divers : type, str, int, float.

Différences de forme avec la liste de Rom :
- upper/lower, pas to_upper/to_lower.
- floor/ceil/round rendent un float (1.0), pas un int.
- min/max prennent une collection, pas deux arguments.
- append(liste, x) mute une liste : le nom est déjà pris.

## À ajouter (absentes vérifiées)

1. JSON : from_json, to_json, to_json_pretty.
   Questions de conception avant implémentation : clés non-chaînes,
   cycles, NaN/infinis, entiers au-delà de 2^53, profondeur maximale,
   erreurs récupérables par ?? (E_CONVERT ?), ordre des clés.
2. Chaînes : trim_start, trim_end.
3. Collections : sort_by, flatten, zip.
   Questions : stabilité du tri, clés incomparables, zip de longueurs
   différentes (troncature ou E_LENGTH ?), flatten d'un niveau.
4. Fichiers : exists, is_file, is_dir, et ajout en fin de fichier.
   Conflit de nom : append est la mutation de liste. Nom à trancher
   par Rom (append_file ? write avec mode ?). Capacités fs.read /
   fs.write à rattacher ; exists ne doit pas fuiter au-delà des
   capacités accordées.
5. Divers : bool(value) — sémantique à trancher (conversion stricte
   ou vérité générale ? le langage est strict, pas de vérité
   implicite ailleurs). range(start,end,step) : redondant avec
   1..10..2, à justifier ou écarter.

## Non décidé

Ordre de réalisation, découpage en lots, noms définitifs, sémantiques
ci-dessus. À reprendre au moment voulu, après clôture du lot 3 et
décision de Rom sur le lot 4.
