PHASE 2B — B3-quater collections, exclusivement B3-R01, validé par
Rom le 2026-12-23. Ne pas retoucher les fonctionnalités validées,
aucune optimisation, aucun élargissement, aucune fusion, aucun
démarrage de B4 sans validation de Rom.

Base : branche feat/phase2b-b3-collections, head audité des deux
côtés f7fb2b46893499be4b724add966a1478a14fba60 (260/260). Les 260
tests sont préservés intégralement. Rust stable, zéro dépendance,
aucun unsafe.

Résidu B3-R01, branches matérialisées : dans
crates/zyq-core/src/interp.rs, les parcours et copies internes de
flatten_value, zip_values et enumerate_value sont comptabilisés aux
budgets coopératifs — checkpoints fuel et échéance à granularité
bornée, les contrôles mémoire ne les remplacent pas. Tests ciblés
sur ces branches avec des collections déjà construites avant
l'application des limites, pour isoler le travail réel des
primitives ; E_FUEL/E_DEADLINE/E_MEMORY non récupérables par ??.

Critères : cinq commandes Cargo debug et release, fmt et Clippy
strict, rapport actualisé, qualification ARM64 et x86-64, ARMv7
explicitement non qualifié, audits indépendants Muse et ChatGPT sur
le commit final, fusion et B4 après validation explicite de Rom.
