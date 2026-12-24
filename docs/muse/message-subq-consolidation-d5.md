CONSOLIDATION D5 — PORTABILITÉ ET DISTRIBUTION ZYQ, validé par Rom
le 2026-12-23. Cinquième sous-lot de la consolidation D1–D6,
bloquante avant v0.1. D6 sur autorisation distincte.

Base : main après fusion D4 (PR #14, merge c4c965f ; vérifier le
head réel au départ). Branche dédiée
feat/consolidation-d5-portability. Les 311 tests existants sont
conservés intégralement. Aucune fusion, tag, release ni publication
sans validation de Rom. Rust stable, zéro dépendance externe, aucun
unsafe, aucune modification des autres projets Ruraam.

Périmètre D5 : MSRV explicite déclarée dans les manifestes,
préférence Rust 1.85.1 Debian 13 si réalisable (remplacer
is_multiple_of si nécessaire, qualifiée par tests réels) ;
plateformes supportées, testées et non qualifiées distinguées
honnêtement (Windows non annoncé sans preuve, Bionic distinct de
Termux/PRoot, ARMv7 non qualifié) ; LICENSE MIT présente ;
distribution musl statique autonome étudiée (binaires ARM64/x86-64,
vérification ELF, taille, SHA-256 ; liaison statique de libc ≠
suppression de libc) ; CI reproductible si faisable sans compte
obligatoire pour l'utilisateur final.

Critères : cinq commandes Cargo debug et release, fmt et Clippy
strict, documentation EN/FR synchronisée, rapport avec SHA, sorties
réelles, taille et SHA-256 du binaire, limites restantes ;
qualification ARM64 et x86-64 ; audit indépendant Muse poussé ;
fusion après validation explicite de Rom.
