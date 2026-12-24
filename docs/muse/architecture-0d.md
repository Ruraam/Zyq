# ZYQ — Phase 0D : architecture technique de l'interpréteur Rust

Statut : conception du 2026-12-23, à valider par Rom. Aucun code écrit,
aucun dépôt créé, rien transmis à SubQ.

## Workspace Cargo

```
zyq/
  Cargo.toml          (workspace)
  crates/
    zyq-core/         moteur embarquable, aucune E/S implicite
    zyq-cli/          binaire zyq : fichier, -e, REPL, expand, check
    zyq-std/          bibliothèque standard (fonctions pures + capacités)
  tests/
    corpus/           corpus normatif exécutable (voir corpus-normatif.md)
```

Rust stable, bibliothèque standard uniquement en v1. Toute dépendance
supplémentaire exige une justification écrite dans le lot qui l'introduit.
Zéro dépendance = portabilité maximale et surface d'audit minimale.

## Pipeline interne (zyq-core)

1. **Lexer** : jetons avec positions (ligne, colonne, offset), règles
   contextuelles `+/`/`*/` en position préfixe, interpolation découpée en
   segments, continuation de ligne résolue ici.
2. **Parser** : descente récursive déterministe suivant l'EBNF 0C-bis,
   AST typé avec spans, diagnostics `E_SYNTAX` localisés avec suggestion.
   Aucune décision grammaticale fondée sur les types d'exécution.
3. **Analyse sémantique** : résolution des portées et des variables en
   emplacements (slots), hoisting des fonctions, détection des captures,
   arité des placeholders, capacités potentiellement nécessaires pour
   `zyq check`. Produit un AST résolu, base commune interpréteur/VM future.
4. **Interpréteur de référence** : évaluation d'arbre sur l'AST résolu,
   sémantique exacte de la spécification, mode `--reference` identique par
   construction en v1. Les optimisations ultérieures se valident par tests
   différentiels contre lui.
5. **Diagnostics structurés** : code stable (`E_TYPE`, `E_OVERFLOW`,
   `E_CAPABILITY`, …), span, message, suggestion ; rendu texte CLI et JSON
   pour les outils et les IA.

## Valeurs

```rust
enum Value {
    None, Bool(bool), Int(i64), Float(f64),
    Str(Rc<str>), List(Rc<RefCell<Vec<Value>>>),
    Dict(Rc<RefCell<Dict>>),          // ordre d'insertion : Vec + index hash
    Range(RangeVal),                  // début, fin, pas signé + magnitude u64
    Stream(Rc<RefCell<dyn Iterator<Item = Result<Value>>>>),
    Func(Rc<Closure>), Native(Rc<NativeFn>),
}
```

Vecteurs homogènes typés (i64/f64/bool) en optimisation interne ultérieure,
invisibles dans la sémantique. Plages jamais matérialisées par défaut.

## Mémoire et cycles

Arène d'instance : registre de tous les objets du tas avec identifiants
internes, comptabilisation en octets, limite configurable. Destruction de
l'instance = vidage forcé des cellules et collections enregistrées dans
l'ordre, rupture déterministe des cycles, libération de l'arène. Valeurs
exposées à l'hôte copiées ou poignées à durée de vie liée. `Rc`/`RefCell`
mono-thread en v1, instance confinée à un thread, instances parallèles
indépendantes.

## Vectoriel et flux

Opérateurs vectoriels implémentés comme primitives sur collections entières
(boucles internes Rust), diffusion scalaire, erreur de longueur stricte.
Flux paresseux par itérateurs pull-based ; map/filter sur flux restent
paresseux, sur liste/plage produisent des listes ; points de matérialisation
exactement ceux de la spécification. `expand` réutilise l'AST résolu pour
afficher forme dépliée et plan (source, étapes, puits, matérialisations,
classes mémoire).

## API embarquable (esquisse)

```rust
let mut engine = zyq_core::Engine::new(Config {
    memory_limit, recursion_limit, fuel, capabilities, ..Default::default()
});
engine.register_fn("host_add", 2, |args| ...)?;
let value = engine.eval("1+2")?;            // Value convertie
let report = engine.capabilities_used();
```

Aucun état global mutable, aucun panic à travers l'API, `exit()` rendu comme
`ExitSignal`, erreurs structurées. Capacités refusées par défaut.

## Portabilité

x86_64 et ARM64 d'abord, ARMv7 ensuite ; aucun code spécifique plateforme
dans le core, les différences (signaux, processus) confinées à la CLI et à
la stdlib capacités. Sémantique entière identique partout ; flottants IEEE
754, transcendantes non garanties bit à bit (spécification 0C-bis §7).

## Future VM sans réécriture

L'AST résolu à emplacements est la frontière : un compilateur bytecode
ultérieur consommera le même AST, la même résolution, les mêmes diagnostics
et la même bibliothèque de primitives. L'interpréteur de référence reste
l'oracle sémantique permanent.

## Plan de tests et critères d'acceptation

- Corpus normatif exécutable : chaque programme valide, sortie attendue,
  programme invalide, code d'erreur et position attendus.
- Tests différentiels référence/optimisé dès la première optimisation.
- Tests d'arène : cycles créés puis instance détruite, mémoire récupérée,
  limite déclenchée proprement.
- Tests CLI : `-e` sans double affichage, codes de sortie, pipe fermé,
  diagnostics sur stderr uniquement.
- Aucun critère de performance en phase 1 : correction d'abord.

## Découpage en lots vérifiables

1. **Lot 1 — premier langage exécutable** : lexer, parser, AST, analyse de
   portées, interpréteur scalaire et vectoriel de base, plages, fonctions,
   placeholders, CLI fichier et `-e`, corpus normatif partiel en tests.
2. Lot 2 : flux, stdin, fichiers, capacités, `??`, diagnostics JSON.
3. Lot 3 : dictionnaires complets, `expand`/`check`, REPL, processus `run`.
4. Lot 4 : API embarquable publique, arène et limites durcies, qualification.
Chaque lot : tests verts, rapport honnête, validation de Rom avant le suivant.

## Corrections finales (2026-12-23)

Sens des dépendances, sans cycle : `zyq-core` ne dépend de rien ;
`zyq-std` dépend de `zyq-core` ; `zyq-cli` dépend de `zyq-core` et
`zyq-std`. Le core ne connaît ni la stdlib ni la CLI ; les primitives sont
enregistrées dans le moteur par la stdlib. Cibles : Linux et Android/Termux
d'abord, x86_64 et ARM64, ARMv7 ensuite, installation rootless, aucun
runtime externe, aucune compilation préalable des scripts, aucun LLVM dans
le moteur. La future VM consommera l'AST résolu ou une IR indépendante de
l'AST source, sans réécriture du langage. Arène à registre faible et
réutilisation d'emplacements ; tests longue durée d'allocations temporaires
dans les critères d'acceptation, indépendants des benchmarks.
