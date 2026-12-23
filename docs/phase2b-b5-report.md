# ZYQ phase 2B, sous-lot B5 — mathématiques

Statut : B5 implémenté et qualifié sur `feat/phase2b-b5-math`. La
consolidation D1–D6 n'est pas engagée (autorisation distincte).

- Base vérifiée : `main` = `4dd78b0866796ffb14706151d5d6fac5012d29ac`
  (fusion B4, PR #9).
- SHA du commit d'implémentation :
  `06a575b8b1a5d4f8fb63f089f51ff01ebf29a435`.
- Head final : le commit qui contient ce rapport.
- Aucune fusion, tag, release ni publication.

## Fonctionnalités réelles

`clamp(value, min, max)`, `sign(n)`, `mean(coll)`, `gcd(a, b)`,
`lcm(a, b)`. Les fonctions existantes `abs floor ceil round sqrt sum
product is_nan is_inf` sont conservées, `min([a,b])`/`max([a,b])` restent
les seules formes.

- **clamp** : `E_RANGE` si `min > max`, `E_DOMAIN` si un argument est NaN,
  comparaisons int/float exactes au-delà de 2^53, valeur sélectionnée
  rendue inchangée (type conservé, aucune conversion flottante inutile).
- **sign** : `-1/0/1` ; `-0.0` et `0.0` → `0` ; infinis → `-1`/`1` ;
  NaN → `E_DOMAIN` ; résultat entier.
- **mean** : table R02 normative intégrée aux specs EN/FR avant le code.
  Conversion f64, accumulation séquentielle gauche→droite depuis `0.0`,
  puis une division par le nombre d'éléments. Aucune réassociation ni
  stabilisation. `E_EMPTY` si vide, `E_TYPE` si élément non numérique,
  consommation unique des flux, O(1) auxiliaire.
- **gcd/lcm** : entiers seuls, arguments négatifs acceptés, résultat
  toujours non négatif, intermédiaires élargis en i128, `gcd(0,0)=0`,
  `lcm(...,0)=0`, `E_OVERFLOW` si le résultat dépasse i64.

## Table R02 de mean (extraite de la spécification)

| Entrée | Résultat |
|---|---|
| vide | `E_EMPTY` |
| élément non numérique | `E_TYPE` |
| un NaN | NaN propagé |
| un seul signe d'infini | cet infini conservé |
| `+inf` et `-inf` | NaN |
| entrées finies dont l'accumulation déborde | résultat IEEE (souvent infini), jamais une valeur finie stabilisée |
| sinon | somme accumulée / nombre |

## Scénarios M01–M04 (sorties réelles)

```
>clamp(15,0,10), clamp(5,0,10)                     => 10 5
clamp(5,10,0)                                     => E_RANGE
>clamp(1.5,0,10), type(clamp(1.5,0,10))             => 1.5 float
>clamp(9007199254740993,9007199254740992.0,1e19), type(...) => 9007199254740993 int
>clamp(-9223372036854775808,-9223372036854775808.0,0), type(...) => -9223372036854775808 int
clamp(NaN,0,1)                                    => E_DOMAIN
>sign(-3), sign(0), sign(3), sign(-0.0), sign(0.0)  => -1 0 1 0 0
>sign(inf), sign(-inf), type(sign(1.5))             => 1 -1 int
sign(NaN)                                         => E_DOMAIN
>mean([1,2,3,4])                                  => 2.5
mean([])                                          => E_EMPTY
mean([1,"a"])                                     => E_TYPE
>mean([1e16,1,-1e16])                              => 0.0  (ordre séquentiel)
>mean([NaN,1])                                    => nan
>mean([inf,1])                                    => inf
>mean([inf,-inf])                                 => nan
>mean([1e308,1e308])                               => inf  (débordement documenté)
limite mémoire 1 Kio : >mean(1..100000)            => 50000.5
>mean(stdin|num), count(stdin)                     => 2.0 0  (consommation unique)
>gcd(12,18), gcd(0,0), gcd(-12,18), gcd(12,-18)     => 6 0 6 6
>lcm(4,6), lcm(0,5), lcm(-4,6)                      => 12 0 12
gcd(-9223372036854775808,0)                        => E_OVERFLOW
lcm(-9223372036854775808,1)                        => E_OVERFLOW
gcd(1.5,2)                                        => E_TYPE
```

## Budgets

- `mean` consomme chaque élément via l'itérateur (tick par élément), sans
  matérialisation ; une limite mémoire basse n'empêche pas `mean` d'une
  grande plage (O(1) auxiliaire).
- `gcd`/`lcm` facturent chaque étape euclidienne ; fuel bas sur une paire
  de Fibonacci → `E_FUEL`.
- Échéance expirée → `E_DEADLINE`. Aucune erreur de budget n'est
  récupérée par `??`.

## expand et check

`expand` annonce les complexités réelles (moyenne en un parcours O(n),
O(1) auxiliaire ; pgcd/ppcm en O(log min) ; clamp O(1) avec comparaisons
exactes et valeur rendue inchangée). `check` connaît noms et arités via les
métadonnées natives, masquage respecté (testé sur `clamp`).

## Tests

- `cargo test --workspace` : **288/288**.
- `cargo test --workspace --release` : **288/288**.
- Détail ARM64 : 78 CLI, 91 core, 25 capacités, 13 collections, 16 JSON,
  6 math, 48 sémantique, 11 chaînes.
- Les 278 tests précédents sont conservés ; 10 nouveaux, aucun supprimé,
  ignoré ni affaibli.

## Qualification x86-64

Sous `qemu-x86_64` (cible musl) : 91 core, 25 capacités, 13 collections,
16 JSON, 6 math, 48 sémantique, 11 chaînes, soit **210 tests x86-64** sans
échec. ARMv7 explicitement non qualifié.

## Binaire ARM64

- Taille : `1 470 224` octets.
- Dépendances : `libc`, `libm`, `libgcc_s` ; aucune crate externe, aucun
  `unsafe`.
- SHA-256 : `398e779e64ed59e175269e654c8f7c90303be4a276311696972235455d574f3b`.

## Limites restantes

- `mean` : débordement d'accumulation IEEE documenté (ex. deux `1e308` →
  `inf`), aucune stabilisation implicite.
- `gcd`/`lcm` : `E_OVERFLOW` dès que le résultat dépasse i64 (ex.
  `gcd(i64::MIN, 0)`).
- Recherche de clé de dictionnaire linéaire, mémoire approximative, garde
  de profondeur, arène O(n) : limites antérieures inchangées.
- Bionic natif et ARMv7 non qualifiés.
- Consolidation D1–D6 non engagée : elle reste bloquante avant v0.1 et
  exige une autorisation distincte.
- Audits indépendants Muse et ChatGPT requis sur ce commit ; fusion après
  validation explicite de Rom.

## B5-bis — réserves d'audit

Corrections strictement correctives du 2026-12-23.

- Base vérifiée : head `e9ee78ee04b9f19551b9e15876c06585206995f1`.
- SHA du commit de correction : `47f2de4785a85aeb08dba2a989cf82e1dd32932b`.
- Head final : le commit qui contient cette mise à jour du rapport.

### B5-R01 — compteur de mean

Le compteur d'éléments utilise une addition vérifiée
(`checked_add`) : tout dépassement rend `E_OVERFLOW`, jamais un bouclage
silencieux.

### B5-R02 — sémantique IEEE documentée

La table R02 des spécifications EN/FR ajoute le cas : accumulation finie
débordant en un infini, puis infini de signe opposé → NaN
(`inf + (-inf)`). Test : `>mean([1e308,1e308,-1e308*10])` → `nan`.

### B5-R03 — corpus et échéance

- Ligne M03j corrigée : `>mean(stdin|num), count(stdin)` sur `1\n2\n3\n`
  → `2.0 0` (matrice alignée sur le test réel).
- `first` sur un flux épuisé rend `E_EMPTY`, jamais `none` (ligne M03k,
  corpus et test dédié).
- Échéance pendant le calcul de `mean` vérifiée par test dédié
  (`mean(1..5000000)` sous échéance de 1 ms → `E_DEADLINE`).

### Validation finale (sorties réelles)

```
cargo fmt --all -- --check        → exit 0
cargo clippy --workspace --all-targets -- -D warnings → propre
cargo test --workspace           → 290/290
cargo test --workspace --release → 290/290
cargo build --release            → OK
```

Détail ARM64 : 78 CLI, 91 core, 26 capacités, 13 collections, 16 JSON,
7 math, 48 sémantique, 11 chaînes. Les 288 tests précédents sont
conservés ; 2 nouveaux, aucun supprimé, ignoré ni affaibli.

### Qualification x86-64

Sous `qemu-x86_64` (musl) : 91 core, 26 capacités, 13 collections,
16 JSON, 7 math, 48 sémantique, 11 chaînes, soit **212 tests x86-64** sans
échec. ARMv7 explicitement non qualifié.

### Binaire ARM64

- Taille : `1 470 248` octets.
- Dépendances : `libc`, `libm`, `libgcc_s` ; aucune crate externe, aucun
  `unsafe`.
- SHA-256 : `00cf0b77a1e6767253c5008e7d44a772dd933e61b75c3375292a2d4889d63b01`.

### Limites restantes

Inchangées : débordement d'accumulation `mean` documenté, `E_OVERFLOW`
gcd/lcm au-delà de i64, Bionic natif et ARMv7 non qualifiés, consolidation
D1–D6 non engagée (autorisation distincte). Audits indépendants Muse et
ChatGPT requis sur ce commit ; fusion après validation de Rom.
