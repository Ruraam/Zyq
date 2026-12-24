# ZYQ Phase 2.1 rapport SubQ (2026-12-24)

Transcription reçue le 2026-12-24 à 15:32 CET. Arbitrage
documentaire, aucun code/commit/push.
Arbitrages normatifs : records immuables champs nommés, enum
fermé variantes nommées, match exhaustif _ dernier bras interdit
ADT fermés sauf justification, modules use explicite DAG topo
lexicographique. Result obligatoire, ? inclus MVP même type E.
Arène append-only par compilation, limites MAX_ARENA_BYTES,
MAX_DEPTH 128, erreur structurée. Zyq produit ELF64 LE x86_64
statique via ByteBuf, aucun as/ld/runtime C final, Rust bootstrap
seulement. Ordre implémentation Bytes/IO/Result vers auto-
compilation. Alternatives rejetées et risques RZ-01 à RZ-07.
GO distinct requis.
