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
