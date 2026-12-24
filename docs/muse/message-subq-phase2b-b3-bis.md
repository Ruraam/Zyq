PHASE 2B — B3-bis collections, strictement correctif, validé par
Rom le 2026-12-23. Aucune nouvelle fonctionnalité, aucune
optimisation, aucune fusion, aucun démarrage de B4 sans validation
de Rom.

Base : branche feat/phase2b-b3-collections, head audité des deux
côtés ee7fc3c91fa35604c7ae05be136b7cb842dd325f (252/252). Les 252
tests sont préservés intégralement. Rust stable, zéro dépendance,
aucun unsafe.

B3-R01 — ressources : comptabiliser parcours, copies et allocations
internes de flatten, zip et enumerate, tampon des flux dérivés
inclus.
B3-R02 — tri : propagation structurée des erreurs de comparaison et
de budget dans sort_by ; travail interne des comparaisons de
chaînes et allocations temporaires du tri stable comptabilisés.
B3-R03 — numérique : supprimer la saturation silencieuse du
compteur d'enumerate sur flux ; tout dépassement → E_OVERFLOW.
B3-R04 — diagnostics : message de discordance de zip paresseux
corrigé, ne jamais inventer une longueur inconnue (actuellement
deux longueurs nulles affichées malgré la différence constatée).

Tests isolant le travail interne : fuel, échéance, mémoire,
propagation non récupérable par ??.

Critères : cinq commandes Cargo debug et release, fmt et Clippy
strict, documentation EN/FR synchronisée, rapport actualisé,
qualification ARM64 et x86-64, ARMv7 explicitement non qualifié,
audits indépendants Muse et ChatGPT sur le commit final, fusion et
B4 après validation explicite de Rom.

Arbitrage de Rom — zip généralisé dès B3 : listes, plages,
séquences et flux acceptés dans les deux sens ; si au moins un
opérande est un flux, retour d'un flux paresseux à consommation
unique ; sans flux, règles actuelles ; E_LENGTH immédiat si les
deux longueurs sont connues, différé sinon dès discordance ;
aucune troncature silencieuse, matérialisation implicite ni
consommation anticipée injustifiée ; alias, erreurs différées et
libération selon les règles existantes ; tirages et allocations
facturés ; tests des deux ordres, longueurs égales/différentes,
vides, arrêt anticipé. Spécifications EN/FR, corpus, matrice et
expand synchronisés. Aucun élargissement supplémentaire, B4 hors
mandat.

Complément B3-R02 : une erreur de comparaison, fuel, échéance ou
mémoire dans sort_by n'est jamais convertie en Ordering::Equal ;
tri stable réellement interruptible, premier diagnostic préservé,
aucune comparaison ni travail supplémentaire après l'erreur, sans
panic ni résultat partiel exposé ; tests de non-régression,
évaluation unique des clés et stabilité conservées.
