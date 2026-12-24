PHASE 2B — B5 mathématiques ZYQ, validé par Rom le 2026-12-23.
Cinquième et dernier sous-lot 2B ; consolidation D1–D6 après B5,
bloquante avant v0.1, sur autorisation distincte.

Base : main après fusion B4 (PR #9, merge 4dd78b0 ; vérifier le head
réel au départ). Branche dédiée feat/phase2b-b5-math. Les 278 tests
existants sont conservés intégralement. Aucune fusion, tag, release
ni publication sans validation de Rom. Rust stable, zéro dépendance
externe, aucun unsafe, aucune optimisation prématurée, aucune
modification des autres projets Ruraam.

Périmètre B5, conformément à docs/specification-2b-en.md B5 :
clamp (E_RANGE si min>max, NaN E_DOMAIN, comparaisons exactes
au-delà de 2^53), sign (-1/0/1, -0.0 et 0.0 → 0, infinis → -1/1,
NaN E_DOMAIN), mean (R02 : conversion f64, accumulation séquentielle
gauche→droite depuis 0.0, division par le nombre, E_EMPTY, E_TYPE,
table normative des non-finis, débordement d'accumulation documenté,
O(1) auxiliaire, consommation unique), gcd/lcm (entiers seuls,
positifs ou nuls, gcd(0,0)=0, lcm zéro si argument nul,
intermédiaires élargis, E_OVERFLOW au-delà de i64). Existantes
conservées abs/floor/ceil/round/sqrt/sum/product/is_nan/is_inf ;
min([a,b])/max([a,b]) seuls, pas de surcharge.

R02 et R03 : cas M01–M04 scindés en scénarios exécutables précis
avant le code, table mean normative incluse. Budgets coopératifs et
mémoire dès la première implémentation, tests fuel/échéance/mémoire
inclus, non récupérables par ?? ; expand annonce les complexités
réelles ; check connaît noms et arités, masquage respecté.

Critères : cinq commandes Cargo debug et release, fmt et Clippy
strict, documentation EN/FR synchronisée si écart, rapport avec SHA,
sorties réelles, taille et SHA-256 du binaire, limites restantes ;
qualification ARM64 et x86-64, ARMv7 explicitement non qualifié ;
audits indépendants Muse et ChatGPT sur le commit final ; fusion
après validation explicite de Rom.

Clarification normative R02 : la table R02 fait foi, intégrée
explicitement aux spécifications EN/FR avant le code ; accumulation
séquentielle IEEE 754 stricte depuis 0.0 puis division par le
nombre d'éléments, NaN propagé, infini de signe unique conservé,
infinis opposés → NaN, débordement d'accumulation documenté, aucun
résultat fini artificiel, aucune réassociation ni stabilisation
implicite. Compléments : gcd/lcm acceptent les négatifs, résultat
toujours non négatif, i64::MIN/i64::MAX/zéros/signes opposés/
débordements testés ; clamp conserve exactitude et type de la
valeur sélectionnée sans conversion flottante inutile ; mean
consomme les flux une seule fois, O(1) auxiliaire, ordre exact et
propagation des erreurs différées préservés. Arbitrages, corpus et
matrice synchronisés avant le code, aucune extension.
