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
