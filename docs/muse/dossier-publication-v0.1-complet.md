# ZYQ — dossier de publication v0.1 complet (2026-12-24)

Phase 1 préparation uniquement. Aucune exécution autorisée.
Référence main 0883c4d, 311 tests, D1–D6 clôturée, interfaces gelées.

## 1. Notes de version v0.1
ZYQ 0.1 — langage interprété ultra-concis (« Write less. Run
fast. »), Rust stable zéro dépendance externe, aucun unsafe.
Vectoriel, flux paresseux, capacités restrictives par défaut,
budgets fuel/mémoire/délais coopératifs, JSON, REPL, API
embarquable, MSRV Rust 1.85.1 prouvée, binaires musl statiques,
LICENSE MIT Ruraam Technologies. Limites : mémoire approximative,
pas de sandbox de chemins, Bionic/ARMv7/Windows non qualifiés.

## 2. Inventaire binaires (rapports D5/D6 relus)
- ARM64 musl : 1 574 152 o, SHA-256
  510fdafb2c835d0484617071b2db0284fde1716ed2362fb6968d4a376058e81c
  statiquement lié, vérifié.
- x86-64 musl : 1 658 688 o, SHA-256
  13a7655f8d4cfeba20d7eafb9575d31b684d7903f2e06a16333e982728962725
  static-pie, documenté.
- ARM64 glibc : 1 476 408 o, référence seulement.

## 3. Provenance
Code 77ce74f (D6-bis) fusionné main 68d7d66, qualification PR #17
main 0883c4d. Binaires reconstruits en release, reproductibilité
prouvée par cmp identique en D5.

## 4. Matrice de qualification
- ARM64 PRoot : fiche 7/7 conforme, qualifié.
- ARM64 UML : compilation 1.85.1 en 55,05 s, fiche 5/7, qualifié
  compilation, partiel fiche.
- x86-64 : QEMU 216 tests, non qualifié matériellement, i7-860 en
  attente.
- Bionic, Termux, ARMv7, Windows : non qualifiés, non annoncés.

## 5. Procédure préparée, non exécutée
Tag v0.1.0 sur main gelée, GitHub Release avec binaires qualifiés
et SHA-256, notes ci-dessus. Chaque étape sur GO distinct de Rom.

## 6. Contrôles
Avant : gel intact, qualification par binaire, SHA recalculés,
notes relues. Après : tag/release vérifiés, SHA des artefacts
publiés recalculés, liens et téléchargements testés.

## 7. Manquants et réserves
Qualification x86-64 i7-860, INPI/EUIPO non interrogés, réserve
ZYQ.ai, risque nom faible à modéré.
