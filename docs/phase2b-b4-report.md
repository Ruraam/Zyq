# ZYQ phase 2B, sous-lot B4 — fichiers et chemins

Statut : B4 implémenté et qualifié sur `feat/phase2b-b4-files-paths`.
B5 n'est pas engagé.

- Base vérifiée : `main` = `2a9b50d14281470660db08b7e3d7343283a6a0c9`
  (fusion B3, PR #8 ; README `1ebc985` préservé dans l'historique).
- SHA du commit d'implémentation :
  `aa58549b7c58193f313659d38cb94cecac136c3a`.
- Head final : le commit qui contient ce rapport.
- Aucune fusion, tag, release ni publication.

## Fonctionnalités réelles

`append_file(path, text)`, `exists(path)`, `is_file(path)`,
`is_dir(path)`, `basename(path)`, `dirname(path)`, `join_path(parts)`.

- **append_file** : crée si absent, conserve le contenu existant, ajoute le
  texte exact sans saut de ligne automatique. Capacité `fs.write`.
  **Non atomique** (ouverture en mode append puis écriture), documenté.
- **exists/is_file/is_dir** : capacité `fs.read`. Absent → `false`.
  Erreur opérationnelle réelle (ex. chemin sous un fichier, permission) →
  `E_IO`, jamais un `false` silencieux. Les liens symboliques sont suivis :
  lien valide → cible ; lien cassé → absent (`false false false`).
- **basename/dirname/join_path** : purement lexicales, aucune capacité,
  aucun accès au système de fichiers, aucune normalisation ni résolution
  physique. Règles Unix (`/`), documentées et testées :
  - `basename("/a/b/")` = `b`, `basename("/")` = `/`, `basename("")` = ``
  - `dirname("a")` = `.`, `dirname("/a")` = `/`, `dirname("")` = `.`,
    `dirname("a//b//")` = `a`
  - `join_path([])` = ``, composant absolu réinitialise
    (`["a","/b","c"]` → `/b/c`), composant vide ajoute un séparateur final
    (`["a",""]` → `a/`), `["","a"]` → `a`.
  - `..` et `.` sont des composants ordinaires, jamais résolus.
- Aucune suppression, renommage, permission ou écriture récursive.

## Budgets

- `join_path` compte chaque octet copié et chaque séparateur avec
  checkpoint tous les 256 octets, mémoire réservée après vérification.
- `basename`/`dirname` parcourent la chaîne par blocs de 256 octets avec
  checkpoint et comptabilisent le résultat.
- `append_file`/`exists`/`is_file`/`is_dir` délèguent à l'hôte : opérations
  natives de confiance, non préemptées (documenté), comme `run`.
- Tests : `join_path` sur 10 000 composants préconstruits → `E_FUEL`, non
  récupéré par `??` ; sous limite mémoire → `E_MEMORY` ; `dirname` d'un
  chemin énorme → `E_MEMORY`.

## Scénarios F01–F04 (sorties réelles)

```
>exists fichier, is_file, is_dir          => true true false
>exists répertoire, is_file, is_dir       => true false true
>exists absent, is_file, is_dir           => false false false
>exists lien valide, is_file, is_dir      => true true false
>exists lien cassé, is_file, is_dir       => false false false
exists("fichier/child")                  => E_IO (jamais false)
append_file(répertoire, "x")              => E_IO
append_file(p,"a"); append_file(p,"b"); len(read(p)) => 2
>basename("/a/b/c.txt"), dirname("/a/b/c.txt"), join_path(["a","b","c"])
                                         => c.txt /a/b a/b/c
>len(basename("")), dirname("")           => 0 .
>basename("/"), dirname("/"), basename("a/.."), dirname("a"), dirname("a/b")
                                         => / / .. . a
>basename("a//b//"), dirname("a//b//")    => b a
>join_path(["a","/b","c"])                => /b/c
>len(join_path([])), join_path(["a",""]), join_path(["","a"])
                                         => 0 a/ a
en embarqué sans hôte : basename("x/y")   => y ; exists("/") => E_CAPABILITY
```

Refus de capacité testés avec manifeste : `exists` sans `fs.read`,
`append_file` sans `fs.write`, jamais récupérés par `??` ; le fichier n'est
pas modifié.

## expand et check

- `expand` annonce les complexités réelles : append hôte O(text) non
  atomique, métadonnées O(1), lexicales O(n) avec résultat comptabilisé,
  `join_path` O(longueur totale).
- `check` connaît noms et arités via les métadonnées natives ; masquage par
  fonction utilisateur respecté (testé sur `append_file`).
- `capability_for` associe `exists/is_file/is_dir` à `fs.read`,
  `append_file` à `fs.write`.

## Tests

- `cargo test --workspace` : **273/273**.
- `cargo test --workspace --release` : **273/273**.
- Détail ARM64 : 77 CLI, 89 core, 23 capacités, 13 collections, 16 JSON,
  44 sémantique, 11 chaînes.
- Les 263 tests précédents sont conservés ; 10 nouveaux, aucun supprimé,
  ignoré ni affaibli.

## Qualification x86-64

Sous `qemu-x86_64` (cible musl) : 89 core, 23 capacités, 13 collections,
16 JSON, 44 sémantique, 11 chaînes, soit **196 tests x86-64** sans échec.
ARMv7 explicitement non qualifié.

## Binaire ARM64

- Taille : `1 468 752` octets.
- Dépendances : `libc`, `libm`, `libgcc_s` ; aucune crate externe, aucun
  `unsafe`.
- SHA-256 : `2abb9b58fc04400c97fc332b02ca4370f8ba533fcaa8e42520936135b9128b73`.

## Limites restantes

- Les opérations de fichiers de l'hôte (append, métadonnées) sont du code
  natif de confiance, non préempté par le budget ; refus et erreurs sont
  structurés.
- Pas de sandbox de chemins : les permissions du système et le manifeste de
  capacités s'appliquent.
- Les liens symboliques sont suivis ; un lien cassé est traité comme
  absent.
- `join_path` suit les règles Unix explicitées ci-dessus, sans résolution
  physique.
- Bionic natif et ARMv7 non qualifiés ; B5 non engagé.
- Audits indépendants Muse et ChatGPT requis sur ce commit ; porte
  Go/No-Go de Rom avant B5 et fusion.

## B4-bis — réserves d'audit

Corrections strictement correctives du 2026-12-23.

- Base vérifiée : head `07bf264c48bcf6330ba3a7cecd621872a44b169f`.
- SHA du commit de correction : `f9435a23512cf4ddfecba8e65cca4ec0a5a58e44`.
- Head final : le commit qui contient cette mise à jour du rapport.

### B4-R01 — typage de join_path

`join_path` exige désormais exactement une liste de chaînes : le type du
conteneur est vérifié avant tout parcours, puis chaque élément. Aucun flux
ni autre itérable n'est consommé implicitement. Test : `join_path(stdin)`
→ `E_TYPE`, puis `first(stdin)` rend bien la première ligne.

### B4-R02 — ressources

- `basename`/`dirname` réutilisent la copie bornée de B2 (`copy_result`),
  avec checkpoints et comptabilisation mémoire ; les parcours facturent
  chaque octet examiné.
- `join_path` copie la liste via `snapshot_budgeted`, valide les éléments,
  puis construit la sortie par blocs de 256 octets (composants vides
  inclus) ; allocations vérifiées avant.
- Tests sur valeurs préconstruites : fuel → `E_FUEL`, échéance pendant le
  traitement → `E_DEADLINE`, limite mémoire → `E_MEMORY`, jamais récupérés
  par `??`.

### B4-R03 — documentation

- Distinction documentée : indices et longueurs en caractères Unicode,
  travail budgété en octets parcourus/copiés.
- Complexités exprimées en nombre de composants et longueur totale
  (`expand` : `O(components + total length)` pour `join_path`,
  `O(length)` pour `basename`/`dirname`).
- Règles lexicales Unix synchronisées dans les specs EN/FR et le corpus
  (`.`, `..` non résolus, séparateurs non normalisés, composants absolus et
  vides, racine, chemins relatifs).
- Interface Rust `Host` documentée pour les utilisateurs embarqués
  (`docs/architecture.md`).

### Validation finale (sorties réelles)

```
cargo fmt --all -- --check        → exit 0
cargo clippy --workspace --all-targets -- -D warnings → propre
cargo test --workspace           → 276/276
cargo test --workspace --release → 276/276
cargo build --release            → OK
```

Détail ARM64 : 77 CLI, 89 core, 24 capacités, 13 collections, 16 JSON,
46 sémantique, 11 chaînes. Les 273 tests précédents sont conservés ;
3 nouveaux, aucun supprimé, ignoré ni affaibli.

### Qualification x86-64

Sous `qemu-x86_64` (musl) : 89 core, 24 capacités, 13 collections, 16 JSON,
46 sémantique, 11 chaînes, soit **199 tests x86-64** sans échec. ARMv7
explicitement non qualifié.

### Binaire ARM64

- Taille : `1 468 584` octets.
- Dépendances : `libc`, `libm`, `libgcc_s` ; aucune crate externe, aucun
  `unsafe`.
- SHA-256 : `c120b748f148e3920c7397abb528c962106884af4f0ac08260932e46290c94ca`.

### Limites restantes

Inchangées : opérations de fichiers de l'hôte non préemptées, pas de
sandbox de chemins, liens cassés traités comme absents, `join_path` lexical
Unix sans résolution physique, Bionic natif et ARMv7 non qualifiés,
B5 non engagé. Audits indépendants Muse et ChatGPT requis sur ce commit ;
fusion et B5 après validation de Rom.

## B4-ter — dernier résidu B4-R02

Correction strictement locale du 2026-12-23.

- Base vérifiée : head `fef5633e5f49a6dd73adf425066fa8fa74318bc0`.
- SHA du commit de correction : `4c8e8380768768d3dab75f4b40b386b641a9d659`.
- Head final : le commit qui contient cette mise à jour du rapport.

Dans `join_path`, les trois boucles (validation des composants, calcul des
dimensions, construction du chemin) consomment désormais le budget
coopératif **une fois par composant**, indépendamment du nombre de
caractères produits ; les composants vides sont comptés. Les frais par
octet de caractère copié restent en plus.

Tests ciblés sur listes préconstruites de composants vides :

```
parts = 10000 × "" ; set_fuel(100) ; join_path(parts)        → E_FUEL
                                  join_path(parts) ?? []    → E_FUEL
parts = 500000 × "" ; échéance 1 ms ; join_path(parts)       → E_DEADLINE
                                       join_path(parts) ?? [] → E_DEADLINE
```

Sans la correction, les boucles de validation/dimension/construction ne consommaient aucun tick et `join_path` de 10 000 composants vides passait avec 100 ticks de fuel.

### Validation finale (sorties réelles)

```
cargo fmt --all -- --check        → exit 0
cargo clippy --workspace --all-targets -- -D warnings → propre
cargo test --workspace           → 278/278
cargo test --workspace --release → 278/278
cargo build --release            → OK
```

Détail ARM64 : 77 CLI, 89 core, 24 capacités, 13 collections, 16 JSON,
48 sémantique, 11 chaînes. Les 276 tests précédents sont conservés ;
2 nouveaux, aucun supprimé, ignoré ni affaibli.

### Qualification x86-64

Sous `qemu-x86_64` (musl) : 89 core, 24 capacités, 13 collections, 16 JSON,
48 sémantique, 11 chaînes, soit **201 tests x86-64** sans échec. ARMv7
explicitement non qualifié.

### Binaire ARM64

- Taille : `1 468 424` octets.
- Dépendances : `libc`, `libm`, `libgcc_s` ; aucune crate externe, aucun
  `unsafe`.
- SHA-256 : `62bd4a75a5b3133c56219a531789f5992dba9fda242f083c2c82ec0c81c8384a`.

### Limites restantes

Inchangées : opérations de fichiers de l'hôte non préemptées, pas de
sandbox de chemins, liens cassés traités comme absents, `join_path` lexical
Unix sans résolution physique, Bionic natif et ARMv7 non qualifiés,
B5 non engagé. Audits indépendants Muse et ChatGPT requis sur ce commit ;
fusion et B5 après validation de Rom.
