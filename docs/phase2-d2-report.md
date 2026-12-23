# ZYQ phase 2, consolidation D2 — robustesse syntaxique

Statut : D2 implémenté et qualifié sur
`feat/consolidation-d2-parser-depth`. D3–D6 ne sont pas engagés.

- Base vérifiée : `main` = `0540b8a0c3fef68e1cd23feb17e357c4f78520a2`
  (fusion D1, PR #11).
- SHA du commit d'implémentation :
  `18191f71d206efb073e591cbbf9e681a9f14d614`.
- Head final : le commit qui contient ce rapport.
- Aucune fusion, tag, release ni publication.

## Budget de profondeur

Un budget de récursion **partagé de 128** couvre désormais toutes les
constructions récursives du parseur :

- expressions et opérateurs (chaînes unaires, puissances),
- parenthèses, listes, dictionnaires,
- appels,
- blocs, instructions, chaînes `else-if`,
- interpolations de chaînes : le sous-parseur d'interpolation **hérite**
  du budget du parseur appelant au lieu de repartir à zéro.

Dépassement = diagnostic `E_SYNTAX` localisé (« syntax nesting is too
deep (limit 128) ») sur le jeton fautif. Aucune entrée ne produit de panic
ni de code 134 sur la pile documentée.

Cohérence : `MAX_VALUE_DEPTH = 128` pour les traversées de valeurs et
`DEFAULT_MAX_CALL_DEPTH = 64` pour les appels. La limite syntaxique et
l'hypothèse de pile (au moins 8 Mio pour un hôte embarqué) sont documentées
dans les spécifications EN/FR §3.

## Tests

Entrées adversariales (200 niveaux) pour chaque construction, avec au
moins deux fois la limite :

```
parens, listes, dictionnaires, appels, unaires, puissances,
blocs, interpolation, else-if, lambdas, itérations
```

Modes couverts :

- **API embarquée** : `zyq-core` sur un fil à grande pile (miroir d'un hôte
  d'embarquement) ; erreur structurée pour les 11 constructions.
- **CLI** : `zyq -e` pour les 11 constructions → code 2, `E_SYNTAX`.
- **check** et **expand** : les 11 constructions → code 2, `E_SYNTAX`.
- **REPL** : session alimentée avec les 11 constructions → diagnostics,
  aucun panic, aucun débordement, session poursuivie.

Niveau modéré (20 niveaux) : les 11 constructions se parsent encore.

## Validation finale (sorties réelles)

```
cargo fmt --all -- --check        → exit 0
cargo clippy --workspace --all-targets -- -D warnings → propre
cargo test --workspace           → 302/302
cargo test --workspace --release → 302/302
cargo build --release            → OK
```

Détail ARM64 : 88 CLI, 93 core, 26 capacités, 13 collections, 16 JSON,
7 math, 48 sémantique, 11 chaînes. Les 299 tests précédents sont conservés ;
3 nouveaux, aucun supprimé, ignoré ni affaibli.

## Qualification x86-64

Sous `qemu-x86_64` (cible musl) : 93 core, 26 capacités, 13 collections,
16 JSON, 7 math, 48 sémantique, 11 chaînes, soit **214 tests x86-64** sans
échec. ARMv7 explicitement non qualifié.

## Binaire ARM64

- Taille : `1 469 920` octets.
- Dépendances : `libc`, `libm`, `libgcc_s` ; aucune crate externe, aucun
  `unsafe`.
- SHA-256 : `5e8768a202080b4b56dec10d78d0931e131806d855a3325c06a056378cbb5d54`.

## Limites restantes

- Budget syntaxique fixe de 128, partagé entre constructions : le nombre
  de niveaux utiles dépend de la construction (par exemple parenthèses
  imbriquées avec d'autres enveloppes).
- Les garanties supposent une pile d'au moins 8 Mio pour l'hôte embarqué ;
  en deçà, un hôte doit abaisser le budget d'appel et ne peut prétendre aux
  mêmes garanties.
- Bionic natif et ARMv7 non qualifiés.
- D3–D6 non engagés (ressources, CLI/processus, portabilité/MSRV,
  maintenance), sur autorisation distincte.
- Audit indépendant Muse requis (ChatGPT temporairement indisponible) ;
  fusion après validation explicite de Rom.
