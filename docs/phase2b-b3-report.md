# ZYQ phase 2B, sous-lot B3 — collections

Statut : B3 implémenté et qualifié sur `feat/phase2b-b3-collections`.
B4–B5 ne sont pas engagés.

- Base vérifiée : `main` = `1894c7951e5b35a830b2a787e63ae6e77bf0405b`
  (fusion B2, PR #7).
- SHA du commit d'implémentation :
  `b1f77a6b6105901eac56da2fe7985fb16eeee940`.
- Head final : le commit qui contient ce rapport.
- Aucune fusion, tag, release ni publication.

## Fonctionnalités réelles

`sort_by(coll, fn)`, `flatten(coll)`, `zip(a, b)`, `enumerate(coll)`,
`find_first(coll, predicate)`.

- **sort_by** : tri stable, clé évaluée exactement une fois par élément,
  entrée non mutée, matérialisant, comparaisons et mémoire facturées au
  budget coopératif.
- **flatten** : un seul niveau, sous-listes immédiates seulement. `list` →
  liste matérialisée ; `range`/`seq` → `seq` paresseuse ; `stream` → flux
  paresseux à tampon partagé. Les handles de flux imbriqués ne sont ni
  tirés, ni dupliqués, ni matérialisés. Scalaires, chaînes, plages, seq,
  dictionnaires conservés tels quels.
- **zip** : paires `[x, y]` ; `E_LENGTH` immédiat si longueurs connues,
  différé sur flux avec un élément supplémentaire consommé (documenté) ;
  paresseux sur seq/flux. En v1, un zip impliquant un flux exige deux
  flux.
- **enumerate** : paires `[index, valeur]` base 0, paresseux sur seq/flux.
- **find_first** : arrêt immédiat, prédicat booléen strict, `none` si
  absence ; ambiguïté d'une correspondance valant `none` documentée.

Chaque primitive consomme le budget à chaque étape (tirages, appels de
fonction, comparaisons, copies) et les allocations matérialisées sont
comptabilisées.

## Scénarios C01–C07 (sorties réelles)

```
>sort_by(["bbb","a","cc"],len)                 => ["a", "cc", "bbb"]
>sort_by([3,1,2,4],(_%2))                      => [2, 4, 3, 1]  (stable)
x=0; f(n)={x=x+1; n}; >sort_by([3,1,2],f), x    => [1, 2, 3] 3 (clé une fois)
a=[3,1,2]; sort_by(a,(_)); >a                  => [3, 1, 2]  (non muté)
>flatten([1,[2,3],4])                          => [1, 2, 3, 4]
>flatten([[1,[2]],3])                          => [1, [2], 3]
a=[]; append(a,a); b=flatten(a); >b[0]==a       => true
>list(flatten(1..3)), type(flatten(1..3))       => [1, 2, 3] seq
>list(take(3, flatten(1..1000000000)))          => [1, 2, 3]
>zip([1,2],["a","b"])                          => [[1, "a"], [2, "b"]]
zip([1,2,3],["a"])                             => E_LENGTH (1)
>list(take(3, zip(1..1000000000, 1..1000000000))) => [[1, 1], [2, 2], [3, 3]]
>enumerate(["a","b"])                          => [[0, "a"], [1, "b"]]
>list(take(3, enumerate(1..1000000000)))        => [[0, 1], [1, 2], [2, 3]]
>find_first(1..100,(_%7==0))                   => 7
x=0; f(n)={x=x+1; n==3}; >find_first(1..10,f), x => 3 3
>find_first([none,1],(_==none))                => none (ambiguïté documentée)
```

Flux : `flatten([s])` ne tire rien (`first(s)` rend la première ligne),
les alias partagent le handle, un flux épuisé reste épuisé, une erreur
différée (`E_IO`) est préservée. `zip` sur flux : `E_LENGTH` différé,
arrêt anticipé avec `take`, erreurs différées propagées. `enumerate` sur
flux paresseux.

## expand et check

- `expand` annonce les complexités réelles des cinq primitives (tri
  stable O(n log n), un niveau pour flatten, `E_LENGTH` pour zip, arrêt
  anticipé pour find_first).
- `check` connaît noms et arités via les métadonnées natives, masquage
  respecté.
- `sort_by` et `find_first` sont des positions formatrices de placeholders
  (spécifications EN/FR §5 synchronisées).

## Tests

- `cargo test --workspace` : **252/252**.
- `cargo test --workspace --release` : **252/252**.
- Détail ARM64 : 73 CLI, 84 core, 18 capacités, 8 collections, 16 JSON,
  42 sémantique, 11 chaînes.
- Les 238 tests précédents sont conservés ; 14 nouveaux, aucun supprimé,
  ignoré ni affaibli.

## Qualification x86-64

Sous `qemu-x86_64` (cible musl) : 84 core, 18 capacités, 8 collections,
16 JSON, 42 sémantique, 11 chaînes, soit **179 tests x86-64** sans échec.
ARMv7 explicitement non qualifié.

## Binaire ARM64

- Taille : `1 466 168` octets.
- Dépendances : `libc`, `libm`, `libgcc_s` ; aucune crate externe, aucun
  `unsafe`.
- SHA-256 : `321261abb6bbf3fdb9ebf13784aec9d6025ca0591c0071d873b36596e8c91ab2`.

## Limites restantes

- `zip` impliquant un flux : deux opérandes flux exigés en v1 (documenté).
- `flatten`/`enumerate` hors des types spécifiés (str, dict) : `E_TYPE`.
- `zip` sur flux : un élément supplémentaire du côté long peut être consommé
  avant `E_LENGTH` (documenté).
- Recherche de clé de dictionnaire linéaire, mémoire approximative,
  garde de profondeur, arène O(n) : limites antérieures inchangées.
- Bionic natif et ARMv7 non qualifiés ; B4–B5 non engagés.
- Audits indépendants Muse et ChatGPT requis sur ce commit ; porte
  Go/No-Go de Rom avant B4 et fusion.

## B3-bis — réserves d'audit

Corrections du 2026-12-23.

- Base vérifiée : head `ee7fc3c91fa35604c7ae05be136b7cb842dd325f`.
- SHA du commit de correction : `6d6d7d3d5c999fb6fe24dc93682d998649cbb946`.
- Head final : le commit qui contient cette mise à jour du rapport.

### B3-R01 — ressources

Les tampons internes de `flatten` (seq et flux dérivés) et les résultats
matérialisés de `zip`/`enumerate` sont comptabilisés auprès du budget
mémoire de l'instance, en plus des hints existants. Le tampon d'un flux
dérivé vit dans le handle partagé, donc les alias voient le même état.

### B3-R02 — tri interruptible

`sort_by` n'utilise plus `sort_by` de la bibliothèque avec conversion
d'erreur en `Ordering::Equal`. Un tri fusion stable maison s'arrête au
premier diagnostic : erreur de comparaison, fuel, échéance ou mémoire.
Aucune comparaison ni travail après l'erreur, aucun résultat partiel
exposé, premier diagnostic préservé. Les comparaisons de chaînes sont
facturées par blocs de 256 octets. Évaluation unique des clés et
stabilité conservées.

### B3-R03 — compteur enumerate

Le compteur d'`enumerate` sur flux ne sature plus : à `i64::MAX`, le
tirage suivant rend `E_OVERFLOW`. Test unitaire avec un flux construit à
`index = i64::MAX`.

### B3-R04 — zip généralisé et message

`zip` accepte listes, plages, séquences et flux dans les deux sens. Si au
moins un opérande est un flux, le résultat est un flux paresseux à
consommation unique ; sinon les règles précédentes s'appliquent. `E_LENGTH`
immédiat si les deux longueurs sont connues, différé sinon. Le message
différé ne fabrique plus de longueurs : « length mismatch between zip
operands ».

```
zip([1,2], stdin)   sur a,b   => [[1, "a"], [2, "b"]]   (type stream)
zip(stdin, [1,2])   sur a,b   => [["a", 1], ["b", 2]]
zip(1..3, stdin)    sur a,b,c => [[1, "a"], [2, "b"], [3, "c"]]
zip(1..3|(_*10), stdin)       => [[10, "a"], [20, "b"], [30, "c"]]
zip([1], stdin)     sur a,b   => E_LENGTH (un élément de plus consommé)
z=zip(stdin,1..1000000000); list(take(2,z)) => 2 paires, stdin garde c
s=stdin; z=zip(s,1..3); list(z); list(s)     => paires puis []
```

### Validation finale (sorties réelles)

```
cargo fmt --all -- --check        → exit 0
cargo clippy --workspace --all-targets -- -D warnings → propre
cargo test --workspace           → 259/259
cargo test --workspace --release → 259/259
cargo build --release            → OK
```

Détail ARM64 : 73 CLI, 85 core, 21 capacités, 11 collections, 16 JSON,
42 sémantique, 11 chaînes. Les 252 tests précédents sont conservés ;
7 nouveaux, aucun supprimé, ignoré ni affaibli.

### Qualification x86-64

Sous `qemu-x86_64` (musl) : 85 core, 21 capacités, 11 collections, 16 JSON,
42 sémantique, 11 chaînes, soit **186 tests x86-64** sans échec. ARMv7
explicitement non qualifié.

### Binaire ARM64

- Taille : `1 464 952` octets.
- Dépendances : `libc`, `libm`, `libgcc_s` ; aucune crate externe, aucun
  `unsafe`.
- SHA-256 : `999efb908a54dede440541f5d0d66941bd4c65fbddd7b4b1b62a370674333f08`.

### Limites restantes

Inchangées : un élément supplémentaire peut être consommé avant `E_LENGTH`
différé, `flatten`/`enumerate` hors types spécifiés = `E_TYPE`, recherche
de clé linéaire, mémoire approximative, Bionic natif et ARMv7 non
qualifiés, B4–B5 non engagés. Audits indépendants Muse et ChatGPT requis
sur ce commit ; fusion et B4 après validation de Rom.

## B3-ter — résidus des collections

Corrections strictement résiduelles du 2026-12-23.

- Base vérifiée : head `3f81a910e12836569737fdaac9fd40ac7ed054fe`.
- SHA du commit de correction : `f0a5f8c799ed28c17d00292190c7656f22aabb7a`.
- Head final : le commit qui contient cette mise à jour du rapport.

### B3-R01 — mémoire persistante des collections

`StreamCore::heap_size` inclut désormais le tampon persistant de `flatten`
sur flux (`pending`), pour toute sa durée de vie : il entre dans le calcul
mémoire de l'instance (`arena_live_bytes`) et pas seulement dans un hint
ponctuel. Test unitaire : un flux `Flatten` avec 1000 valeurs en attente
augmente la mémoire vivante d'au moins `1000 × taille(Value)`.

### B3-R02 — budgets des copies du tri

Toutes les boucles de copie du tri fusion (gauche, droite et restes)
consomment le budget coopératif, en plus de la boucle de comparaison.
Une erreur de budget interrompt le tri comme les erreurs de comparaison.

### B3-R03 — index d'enumerate

L'index est stocké en `i128` pour les séquences comme pour les flux :

- `i64::MAX` est un index valide et est rendu ;
- l'épuisement de la source ne provoque aucun faux dépassement ;
- `E_OVERFLOW` seulement lorsqu'un élément supplémentaire exigerait un
  index non représentable.

Test : flux d'un élément à l'index `i64::MAX` → `[9223372036854775807, "a"]`
puis fin sans erreur ; flux de deux éléments → deuxième tirage
`E_OVERFLOW`.

### Documentation

Matrice synchronisée avec `zip` généralisé (C05g liste+flux, C05h
flux+liste, C05i plage+flux) ; `expand` annonce déjà le comportement réel.
Spécifications EN/FR et corpus à jour depuis le commit précédent.

### Validation finale (sorties réelles)

```
cargo fmt --all -- --check        → exit 0
cargo clippy --workspace --all-targets -- -D warnings → propre
cargo test --workspace           → 260/260
cargo test --workspace --release → 260/260
cargo build --release            → OK
```

Détail ARM64 : 73 CLI, 86 core, 21 capacités, 11 collections, 16 JSON,
42 sémantique, 11 chaînes. Les 259 tests précédents sont conservés ;
1 nouveau, aucun supprimé, ignoré ni affaibli.

### Qualification x86-64

Sous `qemu-x86_64` (musl) : 86 core, 21 capacités, 11 collections, 16 JSON,
42 sémantique, 11 chaînes, soit **187 tests x86-64** sans échec. ARMv7
explicitement non qualifié.

### Binaire ARM64

- Taille : `1 464 776` octets.
- Dépendances : `libc`, `libm`, `libgcc_s` ; aucune crate externe, aucun
  `unsafe`.
- SHA-256 : `23aa71c575bc59d91d67966ed72b226147089e1564057cfc6eb7b1a55af38515`.

### Limites restantes

Inchangées : un élément supplémentaire peut être consommé avant `E_LENGTH`
différé, `flatten`/`enumerate` hors types spécifiés = `E_TYPE`, recherche
de clé linéaire, mémoire approximative, Bionic natif et ARMv7 non
qualifiés, B4–B5 non engagés. Audits indépendants Muse et ChatGPT requis
sur ce commit ; fusion et B4 après validation de Rom.

## B3-quater — budgets des branches matérialisées

Correction exclusivement B3-R01 du 2026-12-23.

- Base vérifiée : head `f7fb2b46893499be4b724add966a1478a14fba60`.
- SHA du commit de correction : `6b3477cd620a9248c37680491b071284c4396e51`.
- Head final : le commit qui contient cette mise à jour du rapport.

Les parcours et copies internes des branches matérialisées de
`flatten_value`, `zip_values` et `enumerate_value` consomment désormais le
budget coopératif (checkpoints fuel/échéance à granularité bornée, tous
les 256 éléments), en plus des contrôles mémoire qui ne les remplacent pas.
La copie d'une sous-liste entière par `flatten` est découpée élément par
élément : elle ne peut plus échapper au budget.

Tests ciblés avec collections construites **avant** application des
limites, pour isoler le travail réel des primitives :

```
x=list(1..100000)
set_fuel(4) ; flatten([x]) / zip(x,x) / enumerate(x)  → E_FUEL
                  (et avec ?? [] : E_FUEL, non récupéré)
x=list(1..1000000)
set_deadline_after(1 ms) ; flatten([x])                → E_DEADLINE
limite mémoire ; flatten([sub])                        → E_MEMORY
                  (et avec ?? [] : E_MEMORY, non récupéré)
```

### Validation finale (sorties réelles)

```
cargo fmt --all -- --check        → exit 0
cargo clippy --workspace --all-targets -- -D warnings → propre
cargo test --workspace           → 262/262
cargo test --workspace --release → 262/262
cargo build --release            → OK
```

Détail ARM64 : 73 CLI, 86 core, 21 capacités, 13 collections, 16 JSON,
42 sémantique, 11 chaînes. Les 260 tests précédents sont conservés ;
2 nouveaux, aucun supprimé, ignoré ni affaibli.

### Qualification x86-64

Sous `qemu-x86_64` (musl) : 86 core, 21 capacités, 13 collections, 16 JSON,
42 sémantique, 11 chaînes, soit **189 tests x86-64** sans échec. ARMv7
explicitement non qualifié.

### Binaire ARM64

- Taille : `1 464 768` octets.
- Dépendances : `libc`, `libm`, `libgcc_s` ; aucune crate externe, aucun
  `unsafe`.
- SHA-256 : `cd2522effdd74c763ccd14285130c9276f00d553e9c6f892dfcd2ccae6725599`.

### Limites restantes

Inchangées : un élément supplémentaire peut être consommé avant `E_LENGTH`
différé, `flatten`/`enumerate` hors types spécifiés = `E_TYPE`, recherche
de clé linéaire, mémoire approximative, Bionic natif et ARMv7 non
qualifiés, B4–B5 non engagés. Audits indépendants Muse et ChatGPT requis
sur ce commit ; fusion et B4 après validation de Rom.

## B3-quinquies — dernier résidu B3-R01 (snapshots)

Correction du 2026-12-23.

- Base vérifiée : head `a085383b83c8e98078830f73bc940dad6d5e0575`.
- `main` a avancé à `1ebc985fb32011d1f09de12e934e78729420dfcc`
  (README uniquement) : préservée, non touchée, aucun écrasement.
- SHA du commit de correction : `720995dad32f72773d809e34e871c538aed9b594`.
- Head final : le commit qui contient cette mise à jour du rapport.

### Résidu

Les copies préalables `list_snapshot` étaient intégrales avant tout
checkpoint. Nouvelle gestion commune `Engine::snapshot_budgeted` pour le
périmètre B3 :

- copie élément par élément, checkpoint fuel/échéance et contrôle mémoire
  tous les 256 éléments (granularité maximale documentée) ;
- dimensions connues et budget mémoire vérifiés **avant** allocation
  (`try_reserve_exact`, échec structuré `E_MEMORY`) ;
- le tampon temporaire est rendu et n'est pas compté artificiellement après
  usage ;
- utilisée par `flatten`, `zip`, `enumerate`, et les tampons `flatten` des
  séquences et des flux.

Relecture de l'ensemble des chemins B3-R01 : `sort_by` (collecte par
itérateur, comparaisons et copies de fusion, comparaisons de chaînes),
`flatten` (source, sous-listes, sortie, tampons de flux), `zip` (snapshots
listes, branches seq/flux), `enumerate` (liste, tampons de flux),
`find_first` (tirage et appels de prédicat). Aucune nouvelle primitive
hors B3 n'est durcie.

Tests : snapshot de 10 000 éléments sous fuel 4 → `E_FUEL` ; sous limite
mémoire → `E_MEMORY` ; succès puis libération (mémoire vivante inchangée) ;
collections préconstruites, vides et sous-listes vides ; erreurs non
récupérées par `??`.

### Validation finale (sorties réelles)

```
cargo fmt --all -- --check        → exit 0
cargo clippy --workspace --all-targets -- -D warnings → propre
cargo test --workspace           → 263/263
cargo test --workspace --release → 263/263
cargo build --release            → OK
```

Détail ARM64 : 73 CLI, 87 core, 21 capacités, 13 collections, 16 JSON,
42 sémantique, 11 chaînes. Les 262 tests précédents sont conservés ;
1 nouveau, aucun supprimé, ignoré ni affaibli.

### Qualification x86-64

Sous `qemu-x86_64` (musl) : 87 core, 21 capacités, 13 collections, 16 JSON,
42 sémantique, 11 chaînes, soit **190 tests x86-64** sans échec. ARMv7
explicitement non qualifié.

### Binaire ARM64

- Taille : `1 465 184` octets.
- Dépendances : `libc`, `libm`, `libgcc_s` ; aucune crate externe, aucun
  `unsafe`.
- SHA-256 : `f0a4c721be3948cb122f32ad8cd61dd784dba77fa41593e11f1a511aa483c7db`.

### Limites restantes

Inchangées : un élément supplémentaire peut être consommé avant `E_LENGTH`
différé, `flatten`/`enumerate` hors types spécifiés = `E_TYPE`, recherche
de clé linéaire, mémoire approximative sans anti-OOM absolu, Bionic natif
et ARMv7 non qualifiés, B4–B5 non engagés. Avec les critères de Rom
couverts, B3-R01 est clôturé ; audits indépendants Muse et ChatGPT requis
sur ce commit, puis validation de Rom avant fusion et B4.
