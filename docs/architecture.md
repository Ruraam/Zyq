# ZYQ — Architecture technique

Workspace Cargo, Rust stable, bibliothèque standard uniquement en v1,
toute dépendance externe justifiée par écrit. Sens des dépendances sans
cycle : `zyq-core` ne dépend de rien, `zyq-std` dépend de core, `zyq-cli`
dépend de core et std. Linux et Android/Termux d'abord, x86_64 et ARM64,
ARMv7 ensuite, rootless, aucun runtime externe, aucun LLVM.

Pipeline core : lexer à positions, parser déterministe suivant la
spécification consolidée, AST avec spans, analyse sémantique (portées,
emplacements, hoisting, captures, arité des placeholders, capacités
potentielles), interpréteur de référence, diagnostics structurés texte et
JSON. L'AST résolu ou une IR indépendante est la frontière vers une future
VM, sans réécriture du langage.

Interpréteur : le module `interp` est découpé (D6, sans changement de
comportement) en `mod.rs` (types, `Engine`, configuration, run, budgets),
`exec` (exécution et appels), `ops` (opérateurs, comparaison, égalité),
`collections` (index, dictionnaires, matérialisation), `construct`
(allocations), `streams` (itération et flux paresseux), `values`
(affichage et conversion hôte) et `helpers` (environnements, plans de
flux, erreurs, arithmétique), avec les tests dans `interp/tests.rs`.

Valeurs :

```rust
enum Value {
    None, Bool(bool), Int(i64), Float(f64), Str(Rc<StrVal>),
    List(Rc<RefCell<Vec<Value>>>), Dict(Rc<RefCell<Dict>>),
    Range(RangeVal), Seq(Rc<SeqVal>), Stream(Rc<RefCell<StreamVal>>),
    Func(Rc<Closure>), Native(Rc<NativeFn>),
}
```

`SeqVal` est une fabrique : elle recrée un itérateur à chaque parcours à
partir de sa source et de sa fonction, en respectant captures par
référence, effets de bord répétés, ordre des erreurs et durée de vie des
références. Aucune matérialisation implicite des plages ou séquences.
Tests requis : réitération, mutation entre deux parcours, arrêt anticipé,
absence de matérialisation massive sur grande plage transformée.

Mémoire : arène d'instance à registre faible et gardes de comptabilité,
temporaires libérés normalement, emplacements réutilisés, destruction
déterministe brisant les cycles restants, aucun emprunt `RefCell` tenu
pendant un appel utilisateur ou natif. API embarquable sans état global,
sans panic à travers l'API, capacités refusées par défaut, `exit()` en
`ExitSignal`. Tests longue durée d'allocations temporaires dans
l'acceptation, indépendants des benchmarks. Aucun critère de performance
en phase 1 : correction d'abord.

Capacités : `zyq-core` définit l'interface d'hôte (`Host`, `LineSource`,
capacités nommées) sans aucune E/S implicite ; `zyq-std` l'expose au
langage ; la CLI fournit l'hôte natif. Un manifeste ne peut que restreindre
les capacités accordées, jamais les élargir. Les flux sont des handles
partagés à consommation unique, fermés à épuisement, erreur ou abandon de
la dernière référence.

Interface d'hôte (Rust embarqué) : le trait `Host` expose entrée standard et
lignes, lecture, écriture, ajout, listage, variables d'environnement,
métadonnées de chemin et exécution de processus. La CLI l'implémente avec le
système ; les tests avec un hôte mémoire. Les opérations d'hôte sont du code
de confiance non préempté par le budget coopératif, documenté comme tel.
