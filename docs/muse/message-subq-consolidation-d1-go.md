GO D1 — interface validée par Rom le 2026-12-23. Implémenter sur
feat/consolidation-d1-capabilities depuis origin/main réel
(4cc408b au moment de l'arbitrage ; vérifier le head au départ),
290 tests reproduits avant modification puis conservés
intégralement.

Interface validée : --allow/--deny répétables avec listes CSV,
--allow-all explicite, --deny prioritaire absolu, manifeste
auto-chargé comme restriction uniquement, refus par défaut uniforme
tous modes. Précisions : --manifest explicite prioritaire sur le
manifeste adjacent automatique, sans repli silencieux en cas
d'erreur ; options CLI distinguées des arguments du programme,
séparateur -- ; lecture du script et de son manifeste par la CLI =
chargement du programme, pas la capacité fs.read du programme.

Critères du mandat D1 inchangés : cinq commandes Cargo debug et
release, fmt et Clippy strict, specs EN/FR, corpus, matrice et
README synchronisés, rapport avec SHA et limites, qualification
ARM64 et x86-64, ARMv7 non qualifié, audits indépendants Muse et
ChatGPT, fusion après validation explicite de Rom. Aucun
élargissement D2–D6.
