CONSOLIDATION D1 — CAPACITÉS ZYQ, validé par Rom le 2026-12-23.
Premier sous-lot de la consolidation D1–D6, bloquante avant v0.1.
D2–D6 sur autorisations distinctes.

Base : main après clôture phase 2B (PR #10, merge aa879fc, README
mis à jour ; vérifier le head réel au départ). Branche dédiée
feat/consolidation-d1-capabilities. Les 290 tests existants sont
conservés intégralement. Aucune fusion, tag, release ni publication
sans validation de Rom. Rust stable, zéro dépendance externe, aucun
unsafe, aucune optimisation prématurée, aucune modification des
autres projets Ruraam.

Périmètre D1 : séparer les permissions demandées par le programme,
celles accordées par l'utilisateur et celles effectivement
utilisées. CLI restrictive par défaut étudiée avec --allow, --deny
et --allow-all explicite. Le manifeste ne constitue jamais une
source autonome d'autorisation : il ne peut que restreindre.
Arbitrage normatif de Rom obligatoire avant implémentation des
choix d'interface ; les interfaces choisies sont listées dans le
rapport pour validation.

Critères : refus E_CAPABILITY non récupérable par ??, y compris en
consommation différée et dans le REPL ; capacités effectives =
requises ∩ accordées si périmètre déclaré, sinon accordées ;
check/expand cohérents ; cinq commandes Cargo debug et release, fmt
et Clippy strict, documentation EN/FR synchronisée, rapport avec
SHA, sorties réelles, taille et SHA-256 du binaire, limites
restantes ; qualification ARM64 et x86-64, ARMv7 explicitement non
qualifié ; audits indépendants Muse et ChatGPT sur le commit
final ; fusion après validation explicite de Rom.

Arbitrage normatif proposé : modèle restrictif par défaut, uniforme
pour scripts fichiers, -e, REPL et API embarquée, aucune exception
permissive pour -e (contenu possiblement externe). Capacités
sensibles refusées par défaut ; --allow explicite, --allow-all pour
usages de confiance, --deny prioritaire en conflit ; manifeste =
déclaration de besoins, jamais source d'autorité ; effectives =
besoins déclarés ∩ droits accordés quand un manifeste existe ;
aucun droit acquis implicitement entre exécutions ; E_CAPABILITY
non récupérable par ?? ; calculs, chaînes, collections, JSON et
sorties standard sans autorisation particulière. Rupture de
compatibilité documentée explicitement (avant première version
publique). Modèle identique tous modes, capacités ≠ sandbox
complète. Specs EN/FR, corpus, matrice et exemples README
synchronisés.

Précisions : effectives = (accordées − refusées) ∩ déclarées quand
un manifeste existe, --allow-all respecte refus explicites et
périmètre du manifeste ; capacité inconnue, manifeste invalide ou
option malformée = refus explicite, jamais retour permissif ;
autorisations REPL fixées au lancement, instance embarquée
uniquement capacités accordées par l'hôte ; non-régression absence
de manifeste, manifeste vide, autorisations partielles, conflits
allow/deny, refus différés, manifeste incapable d'accorder des
droits supplémentaires. Six capacités existantes et comportement
par défaut documentés, stdin et args notamment. check/expand
strictement non exécutants. Aucune sandbox de chemins, permissions
persistantes ni durcissement D2–D6.
