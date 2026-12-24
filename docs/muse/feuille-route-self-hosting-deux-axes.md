# ZYQ — feuille de route self-hosting deux axes (2026-12-24)

Transcription reçue le 2026-12-24 à 14:40 CET. Deux axes séparés :
stabiliser Zyq, construire compilateur auto-hébergé. Rust =
bootstrap temporaire et oracle, produit final compilateur en Zyq.
Réconcilier main v0.1 0883c4d 311 tests D1-D6 et L1/L2
feat/lot2-ssa a5dd288 avant prochain lot.
Phases 0 consolider, 1 spécification self-hosting matrice
capacités, 2 architecture indépendante Rust, 3 frontend Zyq,
4 sémantique IR, 5 optimisations backend, 6 bootstrap G0 G1 G2,
7 self-hosting retrait Rust zéro Rust.
Règles : zéro Rust final, aucun choix imposant Rust, ne pas
réécrire validé sans raison, tests invariants par passe, commit
push par lot sauf interdiction, pas de fonctionnalité sans
justification, self-hosting dès maintenant.
Recommandation : ne pas démarrer L3 immédiatement, prochain lot
Phase 0 + Phase 1 audit acquis et matrice capacités.
