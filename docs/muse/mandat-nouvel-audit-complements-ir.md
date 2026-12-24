ChatGPT, nouvel audit indépendant demandé par Rom, suite à ton
NO-GO sur la spécification IR SSA v0.1 Cell/Ref. Lecture seule,
conception uniquement, aucun code, aucun dépôt modifié.

Quatre compléments préparés en réponse à tes corrections :
1. Modèle formel de durée de vie : identité d'arène, propriété
   des cellules, anti-ABA, invalidation, prolongation explicite.
2. Règles d'échappement : retour/stockage/transmission sous
   garantie explicite, rejet après destruction, transitives et
   collections couvertes.
3. Algorithme du vérificateur : interprocédural, identité commune
   entre chemins, cas négatifs déterministes avec diagnostic.
4. Matrice différentielle oracle : positifs et négatifs, en
   distinguant définis, exécutés, comparés, en attente du
   vérificateur. Une matrice préparée n'est pas une preuve.

Vérifier si les blocages sont levés au niveau documentaire, ce qui
reste expérimental, et verdict GO ou NO-GO pour réexaminer le
Lot A. Interfaces v0.1 gelées, D1–D6 inchangés, 311 tests.
