# ZYQ cible ELF autonome normative (2026-12-24)

Transcription reçue le 2026-12-24 à 15:36 CET. Objectif ZYQ
produit directement ELF64 x86_64 indépendant, sans musl, glibc,
runtime C, assembleur ou linker externe chaîne finale.
ELF64 little-endian x86_64, exécutable Linux autonome statique
sans PT_INTERP, entrée _start backend Zyq, syscalls Linux
directs, aucun libc/runtime C/as/ld final. readelf/objdump/QEMU
vérification seulement. Compilateur produit octets ELF.
Distinction cible Linux x86_64 ABI syscall, non ABI musl,
démarrage sans bibliothèque utilisateur externe. Exigence
normative contrat Zyq.
