# ZYQ — compléments spécification IR après audit NO-GO

Documentaire, 2026-12-24. Répond aux quatre corrections minimales
de l'audit indépendant final. Aucun code, dépôt inchangé.

## 1. Modèle formel de durée de vie
Chaque arène a une identité ; chaque cellule appartient à une
arène propriétaire. Identité de cellule stable, jamais réutilisée
sous une identité confondable (anti-ABA). Destruction d'arène
invalide toutes ses références. Prolongation uniquement explicite
et vérifiable, jamais implicite par une fermeture.

## 2. Règles d'échappement
Fermeture utilisée avant destruction : autorisée. Retournée,
stockée ou transmise avec arène vivante sous garantie explicite :
autorisée. Utilisée après destruction : rejetée. Captures
transitives, collections et valeurs composites couvertes.

## 3. Algorithme du vérificateur
Analyse interprocédurale des références, alias et captures
transitives : retours, paramètres, valeurs conservées. Identité
commune conservée entre chemins de contrôle, pas seulement égalité
de types. Cas négatifs rejetés de façon déterministe avec
diagnostic identifiable.

## 4. Matrice différentielle oracle
Cas positifs et négatifs : captures multiples, alias, modification
observable, boucle fraîche, fermetures échappées, références après
destruction, cellule immuable, capture implicite. Résultats
attendus confrontés à l'oracle Rust, 311 tests référence.

Nouvel audit de ces compléments avant tout réexamen du Lot A.
