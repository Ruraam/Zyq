# ZYQ — spécification IR SSA v0.1 consolidée finale (2026-12-24)

Conception uniquement. NO-GO Lot A maintenu, interfaces gelées,
311 tests référence, oracle Rust conservé.

## 1. Durées de vie
Arènes à identité unique stable ; cellules rattachées à une arène
propriétaire ; anti-ABA : identifiants jamais réutilisés sous une
identité confondable ; invalidation exacte à la destruction ;
prolongation explicite sémantique précise, jamais implicite ;
fermetures partageant une cellule : alias et modifications
observables préservés.

## 2. Échappements
Règles formelles : retours, stockage collections, transmission,
captures transitives, cellules partagées, destruction avec
références subsistantes rejetée. Aucune prolongation implicite.

## 3. Vérificateur — pseudo-code
Suivi interprocédural des identités/provenances, identité commune
entre chemins, relations de durée de vie, captures/échappements
transitifs, rejets déterministes, diagnostics par classe de
violation. Implémentable sans interprétation arbitraire.

## 4. Matrice différentielle
Définis / exécutés / comparés / en attente du vérificateur,
distingués explicitement. Positifs et négatifs : pendantes,
détruites, alias, transitives, échappées. Aucun cas défini présenté
comme validé expérimentalement.

## Preuves et ambiguïtés
Documentaire, expérimentale, compilateur distinguées. Ambiguïtés
résiduelles listées. Nouvel audit sur documents complets, pas
résumés, avant réexamen du Lot A.
