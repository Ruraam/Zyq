# ZYQ phase 1, lot 4 — API embarquable, limites durcies, arène

Statut : lot 4 implémenté et qualifié sur `feat/phase1-lot4-embed`, sans
fusion, tag, release ni publication de crate.

- Base vérifiée : `c890e8673fee6de042d1a8aa882cbbd927c458b3`
  (`main` avait avancé d'un commit README par rapport à `0e3f2434` ;
  Rom a confirmé `c890e86` comme base).
- SHA du commit d'implémentation (4A–4D) :
  `cc408e36edd2c50cbd55d963e89bf17485454bf4`
- Head final : le commit qui contient ce rapport.

## 4A — API embarquable publique

`Engine` est l'instance embarquable, sans état global. L'API publique
expose :

- `eval_source(&str)` → `EvalOutcome::Value(Value)` ou
  `EvalOutcome::Exit(ExitSignal)` ;
- `exit(code)` n'arrête jamais l'hôte : le signal est rendu à l'hôte, qui
  décide (la CLI choisit de sortir) ;
- `to_host_value` → copie possédée (`HostValue`) : scalaires, listes,
  dictionnaires, plages ; valeurs paresseuses/appelables opaques ; cycles
  marqués `Cycle` ; aucune référence pendante ;
- capacités accordées uniquement par l'hôte (`grant_capability`),
  refus `E_CAPABILITY` non récupérable ;
- fonctions natives de l'hôte : code de confiance hors confinement,
  documenté ; réentrée de `run` = `E_REENTRANT`, jamais de panique ;
- `teardown` : destruction déterministe de l'instance.

Couverture L4-01 (API + conversion), L4-02 (isolation), L4-06 (exit) :

```
$ cargo run -p zyq-cli --example embedding
emitted = ["[2, 4, 6]"]
value = 3
host = Int(3)
exit signal = 3 (host still alive)
done
```

`instances_are_isolated` vérifie que deux instances ne partagent aucun
état (variables et erreurs indépendantes).

## 4B — Limites durcies

- Profondeur d'appel configurable (`set_max_call_depth`, défaut 64,
  CLI 256 sur un fil de 32 Mio), borne réelle testée sur pile réduite.
- Fuel et échéance coopératifs : chaque instruction, itération et appel
  consomme un tick ; programme infini arrêté par `E_FUEL`/`E_DEADLINE`.
  Un appel natif bloquant n'est pas préempté (documenté).
- Limite mémoire d'instance optionnelle, comptabilisée approximativement
  sur les objets d'arène vivants ; dépassement `E_MEMORY` structuré.
  Aucune garantie anti-OOM absolue n'est prétendue.

Sortie réelle :

```
$ cargo run -p zyq-cli --example limits
fuel: E_FUEL
deadline: E_DEADLINE
memory: E_MEMORY
depth: E_DEPTH
```

## 4C — Arène bornée

L'enregistrement n'est plus O(emplacements) systématique : liste libre
alimentée par un scan amorti (scan à chaque enregistrement tant que la
table est ≤ 1024 emplacements, puis au plus un scan par `slots`
enregistrements). La fréquence est comptée (`Arena::scans`).

Garanties vérifiées par tests : compteur d'allocations monotone,
temporaires récupérés par `Rc`, emplacements morts réutilisés, cycles
détruits au teardown. Test de charge : 10 000 objets vivants, 5 000
libérés, 10 000 temporaires alloués ; assertion `slots < 25 000` et
`scans < 10 000`, puis destruction propre. Le coût reste amorti O(1) ;
aucune prétention de pire cas O(1).

## 4D — Qualification

```
cargo fmt --all -- --check        → exit 0
cargo clippy --workspace --all-targets -- -D warnings → propre
cargo test --workspace           → 190/190
cargo test --workspace --release → 190/190
cargo build --release            → OK
```

Détail ARM64 : 67 CLI, 71 core, 12 capacités, 40 sémantique. Les 183 tests
précédents sont conservés ; 7 nouveaux, aucun supprimé ni affaibli.
L4-01 à L4-06 sont couverts (voir `test-matrix.md`).

### x86-64

Sous `qemu-x86_64` (musl) : 71 core, 12 capacités, 40 sémantique, soit
**123 tests x86-64** sans échec ; l'exemple d'embarquement x86-64 est
compilé et exécuté avec la même sortie que sur ARM64. Les tests CLI
complets restent ARM64 (relance du binaire sans binfmt). ARMv7 reste à
qualifier.

## Interfaces publiques choisies (à valider)

- `ExitSignal(pub i32)` et `RunOutcome.exit: Option<ExitSignal>` ;
- `EvalOutcome::{Value, Exit}` et `Engine::eval_source` ;
- `HostValue` : `Opaque(&'static str)` pour seq/flux/fonctions, `Cycle`
  pour les collections cycliques ;
- `set_fuel`, `set_deadline`, `set_deadline_after`, `set_memory_limit`,
  `set_max_call_depth` ;
- limite mémoire approximative comptabilisée sur les objets d'arène ;
- scan d'arène amorti décrit ci-dessus.

Spécifications EN/FR synchronisées (§6 mémoire, §11 API embarquable) et
matrice de tests mise à jour.

## Binaire ARM64

- Taille : `1 316 680` octets.
- Dépendances : `libc`, `libm`, `libgcc_s` ; aucune crate externe, aucun
  `unsafe`.
- SHA-256 : `eae07e7cc43b195f83dafb9aa4babf74503940b3feef46e568f95268a08e48aa`.

## Limites restantes

- Limite mémoire approximative (objets d'arène enregistrés), pas de
  garantie anti-OOM absolue ; chaînes et environnements non comptés.
- Fuel/échéance coopératifs : un appel natif bloquant n'est pas préempté.
- Fonctions natives de l'hôte : code de confiance, hors confinement.
- Valeurs tenues par l'hôte après `teardown` : sûres en mémoire mais leur
  contenu de collection est libéré à la destruction de l'instance.
- Arène amortie O(1), pire cas non constant documenté.
- Garde de profondeur fondée sur un budget d'appels.
- Recherche de clé de dictionnaire linéaire.
- ARMv7 non exécuté.
- Réserves hors lot 4 : JSON avancé, error-handling avancé, extensions de
  stdlib, benchmarks comparatifs.

Audits indépendants Muse et ChatGPT requis sur le commit final ; fusion
après validation de Rom et vérification de `main` après fusion. Lot 4 sans
autorisation supplémentaire pour d'autres chantiers.

## Lot 4-bis — protections embarquées

Corrections du 2026-12-23.

- Base vérifiée : head `0d6011221dce4a99ac419e45fae4066d8800a06b`.
- `main` à `75426f4c89bae79e6cfab67ff9c00fadac03ad21` (README/bannière),
  préservée sans écrasement ; aucune fusion.
- SHA du commit de correction : `682e2a7afd0daacd316bb0d2377c64faeb3b6e6f`.
- Head final : le commit qui contient cette mise à jour du rapport.

### BUG-13 — fuel et échéance incomplets

`next_item()` consomme désormais un tick par élément, ce qui couvre
`count`, les réductions `+/`/`*/`, les matérialisations `list(...)`,
`sort`, `unique`, `group_by` et les parcours de flux/séquences. Une
échéance déjà expirée échoue dès le premier tick.

```
$ zyq -e '…'  (API)  set_fuel(4); count(1..100000)      → E_FUEL
                     set_fuel(4); +/(1..100000)         → E_FUEL
                     set_fuel(4); len(list(1..100000))  → E_FUEL
                     set_deadline(Instant::now()); 1+1  → E_DEADLINE
```

Les fonctions natives de l'hôte restent du code de confiance non
préempté : un appel bloquant n'est pas contrôlé (documenté).

### BUG-14 — limite mémoire en fin d'évaluation

Le budget est vérifié pendant les matérialisations (ticks par élément) et
à la frontière de retour vers l'hôte.

```
$ set_memory_limit(1024); a=list(1..100000)  → E_MEMORY
$ set_memory_limit(1024); a=[1..50 littéral] → E_MEMORY (une instruction)
$ set_memory_limit(1024); a=[1]; >len(a)     → 1
```

Comptabilisation approximative sur les objets d'arène enregistrés,
aucune garantie anti-OOM absolue.

### BUG-15 — débordement de pile dans to_host_value

Profondeur bornée (`MAX_VALUE_DEPTH = 128`) pour l'affichage, l'égalité
structurelle et `to_host_value` : diagnostic `E_DEPTH` structuré, hôte
vivant, au lieu d'un code 134.

### BUG-16 — ExitSignal différé

Un `exit` déclenché pendant la matérialisation paresseuse (affichage
implicite, REPL, `list(...)`) est honoré :

```
$ zyq -e '1..3|(_+exit(7))'          → code 7
$ zyq -e '>1..3|(_+exit(7))'         → code 7
$ printf '1..3|(_+exit(7))\n' | zyq --repl → code 7
```

En embarqué, `format_value` rend le diagnostic `E_EXIT` porteur du signal
(`exit_signal()`), sans jamais terminer l'hôte ; `list(...)` rend
`RunOutcome.exit`.

### BUG-17 — intersection des capacités

Le moteur distingue désormais :

- `granted` : ce que l'hôte accorde ;
- `required` : le périmètre déclaré (manifeste) ;
- effectif = `required ∩ granted` si un périmètre est déclaré, sinon
  `granted`.

```
grant_all + required [fs.read]        → fs.read oui, env non
grant [fs.read] + required [fs.read, env] → fs.read oui, env non
grant [fs.read] sans périmètre        → fs.read oui, env non
```

Un hôte sans manifeste conserve donc la possibilité d'accorder
explicitement des capacités. Refus toujours non récupérable.

### Validation finale (sorties réelles)

```
cargo fmt --all -- --check        → exit 0
cargo clippy --workspace --all-targets -- -D warnings → propre
cargo test --workspace           → 199/199
cargo test --workspace --release → 199/199
cargo build --release            → OK
```

Détail ARM64 : 68 CLI, 76 core, 13 capacités, 42 sémantique. Les 190 tests
précédents sont conservés ; 9 nouveaux, aucun supprimé ni affaibli.

### Qualification x86-64

Sous `qemu-x86_64` (musl) : 76 core, 13 capacités, 42 sémantique, soit
**131 tests x86-64** sans échec ; exemples `embedding` et `limits`
recompilés et exécutés avec les mêmes sorties. ARMv7 reste à qualifier.

### Binaire ARM64

- Taille : `1 318 648` octets.
- Dépendances : `libc`, `libm`, `libgcc_s` ; aucune crate externe, aucun
  `unsafe`.
- SHA-256 : `0fb89f5babdf8a8a92494749e029dffd92092f98d630204b9d02dda57c5c8b92`.

### Limites restantes

Inchangées et complétées : budget coopératif (natives bloquantes non
préemptées), mémoire approximative sans anti-OOM absolu, profondeur de
valeurs bornée à 128, arène amortie mais pire cas non O(1), captures de
`check` conservatrices, recherche de clé linéaire, `run` sans sandbox,
ARMv7 non exécuté.

## Lot 4-ter — résidus des protections embarquées

Corrections du 2026-12-23.

- Base vérifiée : head `6efb614d455877346acc78a3519eb425c4527032`.
- `main` à `75426f4c89bae79e6cfab67ff9c00fadac03ad21` (README/bannière),
  préservée ; aucune fusion.
- SHA du commit de correction : `098ffd98d4026422b0fdb1f2091e2a4b86a73f70`.
- Head final : le commit qui contient cette mise à jour du rapport.

### Résidu 1 — échéance sur instance réutilisée

Chaque évaluation vérifie l'échéance et le fuel avant même de parser, y
compris un programme vide. Une instance réutilisée après expiration échoue
donc à nouveau, et une opération sans instruction (`run("")`) aussi.

```
set_deadline(Instant::now()); run("1+1") → E_DEADLINE ; run("1+1") → E_DEADLINE ; run("") → E_DEADLINE
set_fuel(0); run("")                       → E_FUEL
```

### Résidu 2 — fuel des parcours de flux

Chaque tirage de flux consomme le budget coopératif, y compris les chaînes
`map`/`filter`/`take`/`drop` qui peuvent tirer plusieurs éléments pour un
seul résultat. Les tests couvrent un flux filtré sous fuel borné (`E_FUEL`).
Les fonctions natives externes de confiance restent hors préemption,
documenté.

### Résidu 3 — allocations temporaires

Les matérialisations natives signalent leur capacité en cours de
construction via `check_memory_hint`, en plus des contrôles périodiques et
de la frontière hôte. Le modèle reste approximatif (objets d'arène
enregistrés et hints explicites), sans garantie anti-OOM absolue.

```
set_memory_limit(1024); list(1..100000) → E_MEMORY
check_memory_hint(2048) sous 1024       → E_MEMORY
```

### Validation finale (sorties réelles)

```
cargo fmt --all -- --check        → exit 0
cargo clippy --workspace --all-targets -- -D warnings → propre
cargo test --workspace           → 204/204
cargo test --workspace --release → 204/204
cargo build --release            → OK
```

Détail ARM64 : 68 CLI, 80 core, 14 capacités, 42 sémantique. Les 199 tests
précédents sont conservés ; 5 nouveaux, aucun supprimé ni affaibli.

### Qualification x86-64

Sous `qemu-x86_64` (musl) : 80 core, 14 capacités, 42 sémantique, soit
**136 tests x86-64** sans échec. ARMv7 explicitement non qualifié.

### Binaire ARM64

- Taille : `1 317 736` octets.
- Dépendances : `libc`, `libm`, `libgcc_s` ; aucune crate externe, aucun
  `unsafe`.
- SHA-256 : `3222ed291dd83b6ef2a90683786101f5e36e92395fefa68090f1a40c57278824`.

### Limites restantes

Inchangées : budget coopératif (natives externes bloquantes non
préemptées), mémoire approximative sans anti-OOM absolu, profondeur de
valeurs 128, arène amortie mais pire cas non O(1), captures de `check`
conservatrices, recherche de clé linéaire, `run` sans sandbox, ARMv7 non
exécuté.
