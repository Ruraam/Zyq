# ZYQ — décision self-hosting intégral (Rom, 2026-12-24)

Règle permanente non négociable : ZYQ EST LE LANGAGE. ZYQ DOIT
AUSSI ÊTRE LE LANGAGE DE SON PROPRE COMPILATEUR. À LA FIN :
ZÉRO RUST.

Compilateur entièrement en ZYQ, self-hosting intégral. Rust
uniquement bootstrap temporaire, progressivement éliminé, jamais
implémentation finale. Nouvelles fonctionnalités conçues
implémentables en ZYQ ; AST/MIR/SSA/typage/borrow-checker/
optimisations/backend réécrivables en ZYQ ; API Rust jamais
contraintes définitives ; code Rust = bootstrap et référence
comportementale ; tests/spécifications d'équivalence bootstrap
contre compilateur ZYQ ; trajectoire vers compilation de son
propre source puis élimination Rust.
Ne pas recommencer de zéro ni supprimer l'existant sans
justification. Étape actuelle : analyse et documentation
uniquement, aucun code/commit/push sans GO explicite de Rom.

## Réexamen L1/L2/L3
L1 SSA et L2 lowering : modèles et codec à réimplémenter en ZYQ,
spécifications et tests conservés comme référence d'équivalence.
L3 MIR : cadrage à valider sous contrainte implémentable en ZYQ.
Conservé : spécifications, tests, sémantique, oracle Rust
temporaire. Adapté : API et structures trop liées Rust.
Réimplémenté en ZYQ : lexer, parser, typage, SSA, MIR,
vérificateur, optimisations, backend, diagnostics.

## Feuille de route migration
G0 compilateur ZYQ interprété par bootstrap Rust, équivalence
différentielle. G1 compilateur ZYQ produisant natif, comparé
oracle. G2 auto-hébergé reproductible bit à bit, retrait Rust
de la production, référence historique conservée.
