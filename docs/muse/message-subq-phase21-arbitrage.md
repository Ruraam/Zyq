# Message SubQ — Phase 2.1 arbitrage (2026-12-24)

SubQ, GO de Rom : Phase 2.1 arbitrage documentaire, aucun code,
aucun commit/push d'implémentation.
Fermer quatre décisions, transformer la spécification Phase 2 en
contrat d'implémentation vérifiable :
1. Syntaxe et règles exactes records, ADT, match, modules.
2. Result<T,E> obligatoire MVP, décider ? différé ou non,
   justification par besoin compilateur.
3. Arène append-only par compilation, limites explicites,
   erreur structurée au dépassement.
4. Production binaire : ce que Zyq produit lui-même, aides
   externes temporaires acceptables et bornées, zéro Rust final.
Chaque arbitrage avec alternatives écartées, critères
acceptation, tests oracle. Base origin/main@0883c4d, SSA oracle
indépendant, cible x86_64-linux-musl.
Livrable rapport documentaire, aucune implémentation sans GO
distinct de Rom.
