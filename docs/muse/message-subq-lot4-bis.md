```text
LOT 4-bis ZYQ — protections embarquées, validé par Rom le 2026-12-23.

Base : branche feat/phase1-lot4-embed, head audité des deux côtés
0d6011221dce4a99ac419e45fae4066d8800a06b (190/190 debug et release).
Main à 75426f4c89bae79e6cfab67ff9c00fadac03ad21 : divergence README
et bannière uniquement, à préserver sans écrasement lors de la fusion.
Aucune fusion, tag, release ni publication de crate sans validation de
Rom. Aucun élargissement : ni JSON, ni gestion avancée des erreurs, ni
extension stdlib, ni benchmark. Les 190 tests existants sont conservés
intégralement, aucun supprimé, ignoré ni affaibli.

BUG-13 — Bloquant — Couverture incomplète du fuel et de l'échéance
Avec set_fuel(4), count(1..100000), +/(1..100000) et
len(list(1..100000)) réussissent en ne comptabilisant que 2, 1 et 3
ticks. Une échéance déjà expirée laisse aussi réussir certaines
opérations. Les parcours internes des collections et les primitives
natives ZYQ doivent participer au budget coopératif : examiner
next_item(), les réductions et les points de matérialisation.
Préserver la distinction avec les fonctions natives externes de
confiance, dont la préemption reste hors périmètre et documentée.

BUG-14 — Bloquant — Limite mémoire non vérifiée en fin d'évaluation
Avec une limite d'instance de 1 Kio, a=list(1..100000) puis len(a)
réussit et retourne 100000 : le contrôle périodique manque une grosse
allocation quand peu de ticks sont consommés. Vérifier le budget lors
des allocations et matérialisations importantes et aux frontières de
retour vers l'hôte. Tester les dépassements en une seule instruction.
Comptabilisation approximative assumée, aucune garantie anti-OOM
absolue exigée ni prétendue.

BUG-15 — Bloquant — Débordement de pile dans to_host_value()
Une collection profondément imbriquée déborde la pile (code 134, debug
et release) malgré la limite de profondeur d'appel. Borner la
profondeur des traversées de valeurs ou passer en parcours itératif ;
examiner aussi les chemins analogues de formatage et d'égalité
structurelle. Limite atteinte = diagnostic structuré, hôte vivant.

BUG-16 — ExitSignal et évaluations paresseuses
exit() pendant Engine::run() fonctionne, mais pas lors de la
matérialisation ultérieure d'une séquence : en mode calculatrice,
zyq -e '1..3|(_+exit(7))' donne E_EXIT et code 1 au lieu du code 7
(reproduit par Muse) ; au REPL, diagnostic E_EXIT puis la session
continue. Harmoniser exécution directe et différée, y compris
l'affichage implicite : en CLI, respecter le code demandé ; en
embarqué, transmettre le signal sans jamais terminer l'hôte.

BUG-17 — Intersection des capacités
La spécification distingue requises/accordées/utilisées, avec
intersection quand des capacités requises sont explicitement
déclarées ; le moteur ne tient pas compte du périmètre déclaré dans
tous les cas testés. Clarifier puis appliquer le contrat, en
conservant la possibilité pour l'hôte d'accorder explicitement des
capacités quand aucun manifeste ni périmètre n'est déclaré.

Critères de clôture : cinq anomalies corrigées avec tests de
non-régression (opérations natives longues, allocations importantes,
traversées profondes, signaux différés, intersection) ; cinq
commandes Cargo debug et release ; documentation EN/FR et rapport
synchronisés ; qualification ARM64 et x86-64 sur le commit final ;
audits indépendants Muse et ChatGPT sur ce même commit ; clôture et
fusion après validation de Rom, README et bannière de main préservés.
```
