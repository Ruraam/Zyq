# ZYQ phase 2B, sous-lot B1 — JSON natif

Statut : B1 implémenté et qualifié sur `feat/phase2b-b1-json`. B2–B5 ne
sont pas engagés.

- Base vérifiée : `main` = `e7b9b7faf3a7e950806243b78645133b3662dd39`.
- SHA du commit d'implémentation :
  `04c24af5451b48950b0ca9829ba140c6d561bdf7`.
- Head final : le commit qui contient ce rapport.
- Aucune fusion, tag, release ni publication de crate.

## Fonctionnalités réelles

`from_json(str)`, `to_json(value)`, `to_json_pretty(value)`, sans
dépendance externe, sans `unsafe`, Rust stable.

- Mapping RFC 8259 : `null`↔`none`, booléens, chaînes, tableaux↔listes,
  objets↔dictionnaires en ordre d'insertion.
- Nombres : entiers i64 exacts au-delà de 2^53 ; hors i64 refusé ; les
  nombres à fraction/exposant deviennent des flottants finis, sinon refus.
- `to_json` compact, clés en ordre d'insertion ; `to_json_pretty` avec
  deux espaces.
- Refus explicites, jamais de conversion silencieuse ni de `null` :
  clés non textuelles, cycles, NaN, infinis, types sans forme JSON
  (range, seq, flux, fonction).
- `from_json` : clés dupliquées refusées via un index temporaire
  (`HashSet`), Unicode et paires de substitution, contenu après la valeur
  refusé, position en octets dans le message.
- Ressources : profondeur 128 (`E_DEPTH`), hints mémoire pendant la
  construction, fuel/échéance par valeurs et par 256 octets de chaîne.
  Jamais converties en `E_JSON`.

## Scénarios J01–J09 et R01

Sorties réelles (release) :

```
>from_json("\{\"a\":1}")                                  => {"a": 1}
>from_json("9007199254740993")                            => 9007199254740993
from_json("\{\"a\":1,\"a\":2}")                           => E_JSON byte 7, clé `a` (code 1)
>from_json("bad") ?? "fb"                                 => fb, last_error E_JSON
x=1e308*10.0; n=x-x; to_json(n)                           => E_JSON (code 1, non récupérable)
d={}; d["self"]=d; to_json(d)                             => E_JSON (cycle)
to_json({1:"x"})                                          => E_JSON (clé int)
v={"a":[1,2],"b":{"c":true},"z":none};
  >from_json(to_json(v))==v, keys(from_json(to_json(v)))  => true ["a", "b", "z"]
>to_json_pretty({"a":[1,true]})                           => {
                                                              "a": [
                                                                1,
                                                                true
                                                              ]
                                                            }
```

R01 : lecture récupérable (`from_json("bad") ?? "fallback"` → `fallback`,
code 0), sérialisation non récupérable (`to_json({1:"x"}) ?? "fallback"`
→ `E_JSON`, code 1, fallback jamais affiché), `last_error()` conserve le
diagnostic opérationnel, fallback non évalué quand inutile, et limites
basses (fuel/échéance/mémoire) rendant `E_FUEL`/`E_DEADLINE`/`E_MEMORY`
non récupérables.

## Tests

- `cargo test --workspace` : **220/220**.
- `cargo test --workspace --release` : **220/220**.
- Détail ARM64 : 71 CLI, 80 core, 14 capacités, 13 JSON, 42 sémantique.
- Les 204 tests précédents sont conservés ; 16 nouveaux, aucun supprimé,
  ignoré ni affaibli.

Nouveaux tests : 13 dans `zyq-std/tests/json.rs` (J01–J09, RFC 8259,
profondeur, limites de ressources, `??`), 3 dans la CLI (matrice JSON,
cohérence texte/JSON, `expand` et `check`).

## Qualification x86-64

Sous `qemu-x86_64` (cible musl) : 80 core, 14 capacités, 13 JSON,
42 sémantique, soit **149 tests x86-64** sans échec. Binaire CLI x86-64
reconstruit et smoke-testé (`from_json`/`to_json`, diagnostic JSON).
ARMv7 explicitement non qualifié.

## Binaire ARM64

- Taille : `1 391 848` octets.
- Dépendances : `libc`, `libm`, `libgcc_s` ; aucune crate externe, aucun
  `unsafe`.
- SHA-256 : `7a787761186c50bab5a1d6ae3c62d163271e674df215d9356d0343297797f9a6`.

## Limites restantes

- Le span d'un diagnostic `from_json` est l'appel `from_json(...)` ; le
  décalage JSON exact est dans le message (convention documentée EN/FR).
- Modèle mémoire approximatif (objets d'arène et hints de matérialisation),
  pas de garantie anti-OOM absolue.
- Profondeur JSON 128.
- `to_json` refuse les valeurs paresseuses ou appelables au lieu de les
  matérialiser implicitement.
- Recherche de clé de dictionnaire linéaire (les dictionnaires n'ont pas
  été réécrits).
- Qualification Termux/PRoot ARM64 faite ; Bionic natif, ARMv7 et les
  sous-lots B2–B5 restent à qualifier.
- Audits indépendants Muse et ChatGPT, puis porte Go/No-Go de Rom avant
  B2 et fusion.

## B1-bis — réserves d'audit

Corrections strictement correctives du 2026-12-23.

- Base vérifiée : head `fb33cd679f7e81c96f91dd6646cbc3c34c654e44`.
- SHA du commit de correction : `7bb05d634ce654016f64c83f069d0f09d8dd88ce`.
- Head final : le commit qui contient cette mise à jour du rapport.

### B1-R01 — arité et masquage

`check` n'applique l'arité d'une primitive native que si le nom se résout
sur la primitive globale. Fonctions utilisateur, paramètres, `local` et
affectations masquent la primitive : plus de faux `E_ARITY`.

```
from_json(a,b)=a+b; >from_json(1,2)     → check 0 (exécute 3)
f(from_json)=from_json(1,2); >f(1)      → check 0
f()={ local from_json=1; from_json(1,2) } → check 0
from_json=1; from_json(1,2)             → check 0
from_json()                            → E_ARITY, check 2 (vraie primitive)
```

### B1-R02 — profondeur JSON harmonisée

`from_json` et `to_json`/`to_json_pretty` comptent les conteneurs de la
même façon : 128 conteneurs imbriqués acceptés (aller-retour prouvé), 129
refusés par `E_DEPTH`, jamais `E_JSON`.

```
a=1; i:1..128 { a=[a] }; s=to_json(a); b=from_json(s); >a==b  → true
a=1; i:1..129 { a=[a] }; to_json(a)                           → E_DEPTH
from_json("[[…1…]]") avec 128 tableaux                        → list
from_json("[[…1…]]") avec 129 tableaux                        → E_DEPTH
```

### B1-R03 — limites de ressources en sérialisation

Fuel, échéance et mémoire approximative testés sur `to_json` et
`to_json_pretty` : `E_FUEL`, `E_DEADLINE`, `E_MEMORY` propagés, non
récupérables par `??`, jamais convertis en `E_JSON`.

### B1-R04 — exemples documentaires

Les lignes J01 et J03 de `docs/test-matrix-2b.md` montrent désormais la
source ZYQ réellement testée, avec `\{` échappé (obligatoire pour un
accolade littérale dans une chaîne ZYQ).

### Validation finale (sorties réelles)

```
cargo fmt --all -- --check        → exit 0
cargo clippy --workspace --all-targets -- -D warnings → propre
cargo test --workspace           → 223/223
cargo test --workspace --release → 223/223
cargo build --release            → OK
```

Détail ARM64 : 71 CLI, 81 core, 14 capacités, 15 JSON, 42 sémantique. Les
220 tests précédents sont conservés ; 3 nouveaux, aucun supprimé, ignoré
ni affaibli.

### Qualification x86-64

Sous `qemu-x86_64` (musl) : 81 core, 14 capacités, 15 JSON, 42 sémantique,
soit **152 tests x86-64** sans échec. ARMv7 explicitement non qualifié.

### Binaire ARM64

- Taille : `1 391 832` octets.
- Dépendances : `libc`, `libm`, `libgcc_s` ; aucune crate externe, aucun
  `unsafe`.
- SHA-256 : `56efdc10084f4e8d07f551fbeb612237df449ed5687c741ed0bf6883e9cb3c8e`.

### Limites restantes

Inchangées : span `from_json` = appel avec offset dans le message,
mémoire approximative, profondeur JSON 128, valeurs paresseuses refusées
par `to_json`, recherche de clé linéaire, Bionic natif et ARMv7 non
qualifiés, B2–B5 non engagés. Audits indépendants Muse et ChatGPT requis
sur ce commit ; fusion et B2 après validation de Rom.

## B1-ter — offsets exacts des diagnostics JSON

Correction minimale du 2026-12-23.

- Base vérifiée : head `078fd57138a667af298ee0a9d994f8fc960b0213`.
- SHA du commit de correction : `5c15fc2a18621c561e33e0e7c405b003980e4a67`.
- Head final : le commit qui contient cette mise à jour du rapport.

Le séparateur, les deux-points et le début d'échappement fautifs sont
mémorisés avant consommation ; le diagnostic pointe donc l'octet fautif,
plus l'octet suivant.

Offsets exacts vérifiés par test :

```
from_json("[1 2]")        → byte 3
from_json("[1,2}")        → byte 4
from_json("\{\"a\" 1}")   → byte 5
from_json("\{\"a\":1 2}") → byte 7
from_json("\{1:2}")       → byte 1
from_json("\"\\q\"")      → byte 1
from_json("\"\\u12x4\"")  → byte 5
from_json("\"\\udc00\"")  → byte 1
from_json("[1")          → byte 2
```

### Validation finale (sorties réelles)

```
cargo fmt --all -- --check        → exit 0
cargo clippy --workspace --all-targets -- -D warnings → propre
cargo test --workspace           → 224/224
cargo test --workspace --release → 224/224
cargo build --release            → OK
```

Détail ARM64 : 71 CLI, 81 core, 14 capacités, 16 JSON, 42 sémantique. Les
223 tests précédents sont conservés ; 1 nouveau, aucun supprimé, ignoré ni
affaibli.

### Qualification x86-64

Sous `qemu-x86_64` (musl) : 81 core, 14 capacités, 16 JSON, 42 sémantique,
soit **153 tests x86-64** sans échec. ARMv7 explicitement non qualifié.

### Binaire ARM64

- Taille : `1 391 856` octets.
- Dépendances : `libc`, `libm`, `libgcc_s` ; aucune crate externe, aucun
  `unsafe`.
- SHA-256 : `2dbef61bbea004abf3747411852ca8a5aa6c832937cd08387fed818cfb5a256c`.

### Limites restantes

Inchangées : span `from_json` = appel avec offset exact dans le message,
mémoire approximative, profondeur JSON 128, valeurs paresseuses refusées
par `to_json`, recherche de clé linéaire, Bionic natif et ARMv7 non
qualifiés, B2–B5 non engagés. Audits indépendants Muse et ChatGPT requis
sur ce commit ; fusion et B2 après validation de Rom.
