```text
LOT 4-ter ZYQ — résidus des protections embarquées, validé par Rom
le 2026-12-23. Strictement correctif.

Base : branche feat/phase1-lot4-embed, head audité des deux côtés
6efb614d455877346acc78a3519eb425c4527032 (199/199 debug et release,
BUG-15/16/17 confirmés corrigés). Main à
75426f4c89bae79e6cfab67ff9c00fadac03ad21, README et bannière à
préserver sans écrasement lors de la fusion. Aucune nouvelle
fonctionnalité, aucune optimisation, aucune fusion, tag, release ni
publication de crate sans validation de Rom. JSON, extensions stdlib
et gestion avancée des erreurs restent en réserve pour une étape
ultérieure. Les 199 tests existants sont conservés intégralement,
aucun supprimé, ignoré ni affaibli.

Résidu 1 — BUG-13 échéance : une instance réutilisée peut encore
exécuter une évaluation malgré une échéance déjà expirée. La
vérification doit être effective dès chaque nouvelle évaluation, y
compris la première instruction et les opérations sans tick apparent.

Résidu 2 — BUG-13 fuel : certaines consommations internes des flux
ne sont pas correctement comptabilisées. Toutes les opérations de
parcours — flux, séquences, réductions, matérialisations, primitives
natives ZYQ — doivent respecter le budget coopératif. Les fonctions
natives externes de confiance restent hors préemption, documentées.

Résidu 3 — BUG-14 mémoire : certaines allocations temporaires
échappent à la comptabilisation du plafond. Les matérialisations
intermédiaires doivent être prises en compte pendant leur
construction, dans les limites du modèle approximatif retenu ;
aucune garantie anti-OOM absolue exigée ni prétendue.

Critères de clôture : trois résidus corrigés avec tests de
non-régression dédiés (instance réutilisée après échéance, parcours
de flux sous fuel borné, allocations temporaires sous plafond) ;
cinq commandes Cargo debug et release ; documentation EN/FR
synchronisée ; rapport actualisé ; qualification ARM64 et x86-64 au
niveau déjà atteint, ARMv7 explicitement non qualifié ; audits
indépendants Muse et ChatGPT sur le commit final ; clôture et fusion
après validation de Rom, README et bannière de main préservés.
```
