# Dossier final consolidé Zyq v0.1 — traçabilité A1-A3 (SubQ, 2026-12-24)

Transcription du rapport SubQ reçu en captures le 2026-12-24 à
01:01-01:02 CET. Périmètre documentaire uniquement, aucun
binaire reconstruit, SHA revérifiés inchangés.

## Traçabilité A1-A3
Les trois binaires produits depuis le même état source, committé
tel quel sous dd4509d84bcb716b60c04cd4dc64ab97651559a4.
- A1 glibc 1 476 408 o, SHA
  6353b31f44131a96d4f21cd4969ef38d8f78ced8cda551a3c105fdf39abb6a21,
  aarch64-unknown-linux-gnu par défaut, Debian 13 ARM64 PRoot
  S24+, /root/Zyq, cc GCC 14.2.0, lto thin, édition 2021,
  reproductibilité cmp identique.
- A2 musl ARM64 1 574 152 o, SHA
  510fdafb2c835d0484617071b2db0284fde1716ed2362fb6968d4a376058e81c,
  aarch64-unknown-linux-musl explicite.
- A3 musl x86-64 1 658 688 o, SHA
  13a7655f8d4cfeba20d7eafb9575d31b684d7903f2e06a16333e982728962725,
  x86_64-unknown-linux-musl explicite, linker x86_64-linux-gnu-gcc.
Builds exécutés avant le commit correctif, arbre contenant
exactement les 5 fichiers committés, git status pré-commit à
l'appui.

## Lien main gelé
dd4509d8 → 77ce74ff17ff656f18510b7387aeafb5c905b565 → merge
68d7d66ffcbf153f5dc5bce5853be26f930ee6a9 (PR #16) →
1d77a5c5e2068484f164aa7bdcb84656614c3ce6 → merge
0883c4d3d42b8b12505b2367e52367494f2cde68 (PR #17), tête gelée.
Preuve d'identité : crates hash 7932449da30fefa61ce2f6bb331e70785f8b3c8c,
Cargo.toml 76d42718cba23eb3e0ecf378bb408dba0bbd1df4, Cargo.lock
347ff9556d908f369d3cb423ae247ccb42b2fcf1 identiques ; diff net
distant limité à docs/phase2-d6-report.md et
docs/ZYQ-ANDROID-QUALIFICATION.md.

## Qualification
ARM64 PRoot 7/7 + 311+311 natifs ; UML compilation, fiche 5/7 ;
x86-64 QEMU 216, i7-860 en attente. Bionic/ARMv7/Windows non
pris en charge. GO publication réservé à Rom.
