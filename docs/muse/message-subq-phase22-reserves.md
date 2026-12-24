# Message SubQ — Phase 2.2 réserves (2026-12-24)

SubQ, GO de Rom : Phase 2.2 clôture réserves contractuelles,
documentation uniquement, aucun code.
Fermer quatre réserves :
1. ABI syscall Linux x86_64 exacte et format ELF64 autonome
   exact, sans PT_INTERP, _start, syscalls directs, aucun
   libc/musl/as/ld final.
2. Valeurs numériques limites mémoire, MAX_ARENA_BYTES défaut,
   MAX_NODES, MAX_DEPTH 128, erreurs structurées.
3. Représentation ADT récursifs par handles arène, identité,
   durée de vie, pas de pointeurs exposés.
4. Vérification formelle exhaustivité match, algorithme,
   diagnostics, règle _ ADT fermés.
Base origin/main@0883c4d, SSA oracle indépendant. Livrable
rapport documentaire, aucune implémentation sans GO distinct
Phase 3 de Rom.
