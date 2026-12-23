# ZYQ phase 2B, sous-lot B2 — chaînes de caractères

Statut : B2 implémenté et qualifié sur `feat/phase2b-b2-strings`. B3–B5 ne
sont pas engagés.

- Base vérifiée : `main` = `6b29aa740f3f100d1fff024f32349d6df9cbb823`
  (fusion B1 `2fda427` + README).
- SHA du commit d'implémentation :
  `2cd3f9aa8efd9de7550fe9843f324cf44a41cd1c`.
- Head final : le commit qui contient ce rapport.
- Aucune fusion, tag, release ni publication.

## Fonctionnalités réelles

`trim_start(str)`, `trim_end(str)`, `find(str, substring)`, `repeat(str, n)`.
Les fonctions existantes sont conservées ; aucun alias `to_upper`/`to_lower`,
aucune regex. Zéro dépendance externe, aucun `unsafe`, Rust stable.

- `trim_start`/`trim_end` : même définition d'espace Unicode que `trim`
  (propriété White_Space, y compris U+00A0 et U+2003), tabulations et sauts
  de ligne compris.
- `find` : index base 0 en **points de code Unicode**, `none` si absent,
  `0` pour la sous-chaîne vide. Aucune normalisation Unicode implicite. Pire
  cas O(n·m) documenté.
- `repeat` : `n` entier ; `repeat(str,0)=""`, `n<0` = `E_RANGE`, chaîne vide
  immédiate quel que soit `n`, dimension `checked_mul` et budget mémoire
  vérifiés **avant** allocation, `E_OVERFLOW`/`E_MEMORY`, jamais d'allocation
  partielle. Conversion i64→usize vérifiée pour les cibles 32 bits.

## Scénarios S01–S03 (sorties réelles)

```
>trim_start("  ab ")                                  => "ab "
>trim_end("  ab ")                                    => "  ab"
>len(trim_start("")), len(trim_end(""))                => 0 0
s="  x  "; >trim_start(s)=="x  ", trim_end(s)=="  x", trim(s)=="x" => true true true
>len(trim_start("\t\n x")), len(trim_end("x \t\n"))    => 1 1
>len(trim_start("   ")), len(trim_end("   "))          => 0 0
>find("héllo","l")                                    => 2
>find("abc","z")                                      => none
>find("abc","")                                       => 0
>find("a😀b😀","😀")                                   => 1
>find("e<U+0301>x","x")                                => 2
>find("é","e")                                        => none
>find("😀a","a")                                      => 1
>repeat("ab",3)                                       => ababab
>len(repeat("ab",0))                                  => 0
>len(repeat("",9223372036854775807))                   => 0
repeat("ab",-1)                                       => E_RANGE (1)
repeat("ab","x")                                      => E_TYPE (1)
repeat("ab",9223372036854775807)                       => E_OVERFLOW ou E_MEMORY (1)
limite mémoire 1 Kio : repeat("ab",1000000)            => E_MEMORY (1)
```

Cas complémentaires testés : espaces Unicode littéraux (U+00A0, U+2003),
chaîne vide, tout-espaces, cohérence avec `trim`, accents combinés,
occurrences multiples, emoji, caractères multi-octets, types incorrects,
`repeat("", -1)` = `E_RANGE`, budget mémoire avant allocation.

## expand et check

- `expand` annonce les complexités réelles : `find` en O(n·m) pire cas
  documenté, `repeat` en O(taille produite) temps et mémoire avec contrôle
  avant allocation, `trim_*` en O(n).
- `check` connaît les noms et arités via les métadonnées natives ; une
  fonction utilisateur qui masque `find`/`repeat` ne produit pas de faux
  `E_ARITY` (leçon B1-R01), vérifié par test.

## Tests

- `cargo test --workspace` : **231/231**.
- `cargo test --workspace --release` : **231/231**.
- Détail ARM64 : 72 CLI, 83 core, 14 capacités, 16 JSON, 42 sémantique,
  4 chaînes.
- Les 224 tests précédents sont conservés ; 7 nouveaux, aucun supprimé,
  ignoré ni affaibli.

## Qualification x86-64

Sous `qemu-x86_64` (cible musl) : 83 core, 14 capacités, 16 JSON,
42 sémantique, 4 chaînes, soit **159 tests x86-64** sans échec. ARMv7
explicitement non qualifié.

## Binaire ARM64

- Taille : `1 393 544` octets.
- Dépendances : `libc`, `libm`, `libgcc_s` ; aucune crate externe, aucun
  `unsafe`.
- SHA-256 : `42375d175511a0b4edd8490417439985933bd98477b6bbd5a5fc3e0aa95810f6`.

## Limites restantes

- `find` : pire cas O(n·m) documenté (algorithme de recherche standard de la
  bibliothèque Rust).
- `repeat` : pas de garantie anti-OOM absolue ; une taille valide mais
  gigantesque peut échouer en `E_MEMORY` via `try_reserve`, sans allocation
  partielle.
- Modèle mémoire embarqué approximatif (hints explicites).
- Bionic natif et ARMv7 non qualifiés ; B3–B5 non engagés.
- Audits indépendants Muse et ChatGPT requis sur ce commit ; porte
  Go/No-Go de Rom avant B3 et avant fusion.
