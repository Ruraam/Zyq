# ZYQ Specification 0C-bis — Normative Consolidation (EN)

Status: normative amendments of 2026-12-23. Where this document conflicts
with `specification-0c-en.md`, **this document wins**. French translation
synchronized in `specification-0c-bis-fr.md`.

## 1. Corrected precedence and canonical parenthesization

The 0C grammar was inconsistent: it parsed `1..10|f` as `1..(10|f)`. The
layered grammar below fixes pipe/range/additive interaction. Canonical
forms (AST in prefix notation):

| Expression | Canonical | AST |
|---|---|---|
| `1..10|f` | `(1..10)|f` | `map(f, range(1,10))` |
| `1..10..2|f` | `(1..10..2)|f` | `map(f, range(1,10,2))` |
| `a|f|g` | `(a|f)|g` | `map(g, map(f, a))` |
| `a|(_*2)+1` | `(a|(_*2))+1` | `add(map(fn(x)=x*2, a), 1)` |
| `a+b|f` | `a+(b|f)` | `add(a, map(f, b))` — pipe binds tighter than `+` on the right operand; write `(a+b)|f` for the other reading |
| `a|?(_>2)|(_^2)` | `(a|?(_>2))|(_^2)` | `map(fn(x)=x^2, filter(fn(x)=x>2, a))` |
| `+/(2..100..2)^2` | `+/((2..100..2)^2)` | `reduce(+, pow(range(2,100,2),2))` = 171700 |
| `(+/a)^2` | `(+/a)^2` | `pow(reduce(+,a),2)` |
| `-2^2` | `-(2^2)` | -4 |
| `2^-2` | `2^(-2)` | 0.25 |
| `2^3^2` | `2^(3^2)` | 512 (right associative) |
| `a??b??c` | `a??(b??c)` | right associative, lazy |
| `i:1..10 >i` | iteration over `1..10`, body `>i` | prints 1..10 |

## 2. Complete grammar (EBNF)

```ebnf
program      = { separator } { statement { separator } } ;
separator    = NEWLINE | ";" ;
statement    = emit | const_decl | local_decl | func_decl | if_stmt
             | while_stmt | iter_stmt | return_stmt | break_stmt
             | continue_stmt | assign_or_expr ;
emit         = ">" expr { "," expr } ;
const_decl   = "const" IDENT "=" expr ;
local_decl   = "local" IDENT "=" expr ;
func_decl    = IDENT "(" [ params ] ")" "=" ( expr | block ) ;
params       = IDENT { "," IDENT } ;
if_stmt      = "if" expr block [ "else" ( block | if_stmt ) ] ;
while_stmt   = "while" expr block ;
iter_stmt    = IDENT ":" expr ( block | statement ) ;
return_stmt  = "return" [ expr ] ;
break_stmt   = "break" ;  continue_stmt = "continue" ;
assign_or_expr = target "=" expr | expr ;
target       = IDENT | postfix_index ;   (* a[i]=v, d[k]=v *)
block        = "{" { separator } { statement { separator } } "}" ;
expr         = coalesce ;
coalesce     = logic_or [ "??" coalesce ] ;            (* right assoc *)
logic_or     = logic_and { "or" logic_and } ;
logic_and    = comparison { "and" comparison } ;
comparison   = additive [ comp_op additive ] ;         (* non-associative *)
comp_op      = "=="|"!="|"<"|"<="|">"|">="|"in" ;
additive     = pipe_expr { ("+"|"-") pipe_expr } ;
pipe_expr    = range_expr { ("|" | "|?") pipe_stage } ;
pipe_stage   = IDENT | placeholder_fn | lambda | call_expr ;
range_expr   = sum_expr [ ".." sum_expr [ ".." sum_expr ] ] ;
sum_expr     = product { ("+"|"-") product } ;
product      = unary { ("*"|"/"|"//"|"%") unary } ;
unary        = ("-"|"not"|"!") unary | reduction | power ;
reduction    = ("+/" | "*/") power ;
power        = postfix [ "^" unary ] ;                 (* right assoc *)
postfix      = primary { "(" [ args ] ")" | "[" subscript "]" } ;
args         = expr { "," expr } ;
subscript    = range_expr | expr ;   (* range syntax = slice, else index/mask *)
primary      = literal | IDENT | list | dict | "(" expr ")"
             | placeholder_fn | lambda | if_expr | block_expr ;
list         = "[" [ expr { "," expr } ] "]" ;
dict         = "{" [ expr ":" expr { "," expr ":" expr } ] "}" ;
lambda       = IDENT "->" expr | "(" params ")" "->" ( expr | block )
             | "(" ")" "->" ( expr | block ) ;
placeholder_fn = "(" expr ")" ;  (* containing placeholders, see §4 *)
if_expr      = "if" expr block "else" block ;
literal      = INT | FLOAT | STRING | "true" | "false" | "none" ;
```

Lexical rules completing the grammar:

- Keywords: `if else while return break continue const local true false
  none and or not in`. **`for` is removed** — iteration is `i:collection`.
  `in` is a comparison-level operator: `x in coll` → bool (list/range/dict
  key/string substring); `not in` does not exist, write `not (x in y)`.
- `+/` and `*/` are lexed as single tokens **only in prefix position**
  (previous token cannot end an expression); elsewhere `+` `/` are separate,
  so `a+/b` is `a + (/b)` → syntax error, never a reduction. Deterministic,
  decided by previous token class only.
- Continuation: newline is ignored inside `()[]{}`, after a binary operator,
  comma, `|`, `|?`, `??`, `..`, `=`, and before a line starting with `|` or
  `|?`. Otherwise newline separates statements. `;` always separates.
- Block vs dict: `{` in statement position starts a block; in expression
  position, `{` followed by `expr ":"` or `}` is a dict, otherwise a block
  expression. Decided by bounded lookahead, never by runtime types.
- Index vs mask vs slice: slice is grammatical (`a[1..3]`); index and mask
  share grammar (`a[expr]`) and are distinguished by the value type at
  runtime (int/str = index/key, list-of-bool = mask) — grammar stays
  type-independent, semantics is typed and documented.
- String interpolation: `"{expr}"`, braces nest, inner strings may contain
  their own interpolation, `\{` is a literal brace. Unterminated
  interpolation is a syntax error at the opening brace.
- Unused symbols removed: standalone `?` and keyword `for` do not exist.

## 3. Equality: structural vs elementwise

Rom's exploratory preference is adopted, it is the coherent option:

- `a == b`, `a != b`: **structural** equality, always a scalar bool.
  `[1,2,3]==[1,2,4]` → `false`. Different lengths → `false`, never error.
  Dicts compare by key set and values, order-insensitive. Nested structures
  compare recursively. `1 == 1.0` → `true` (numeric), `1 == true` → type
  error (strict), NaN == NaN → `false`.
- Ordering comparisons are **vectorized**: `a>2` → list of bool (mask);
  `a>b` elementwise, equal lengths required, mismatch is an error.
  Scalar-scalar stays scalar. Dicts have no ordering comparisons.
- `eq(a,b)`: elementwise equality returning a mask; `eq(a,2)` broadcasts.
  Length mismatch is an error. This makes masks composable:
  `a[eq(a,0)]`, `count(eq(a,0))`.

## 4. Placeholders: formal transformation

A parenthesized expression containing placeholders not nested in an inner
placeholder function, lambda, or block is a function. `expand` translations:

| Source | Expand |
|---|---|
| `(_*_)` | `x->x*x` |
| `(_1-_2)` | `(x,y)->x-y` |
| `(_^2+1)` | `x->x^2+1` |
| `((_+1)*2)` | `x->(x+1)*2` — inner parens are grouping, no new function |
| `contains(_,"ERROR")` | `x->contains(x,"ERROR")` |
| `split(_," ")[2]` | `x->split(x," ")[2]` |
| `a|(_+sum(b|(_*2)))` | `map(x->x+sum(map(y->y*2,b)), a)` — inner `_` binds to inner function |

Rules: grouping parentheses without placeholders never create a function;
nested placeholder groups bind innermost-first; arity = number of distinct
`_n` (or 1 for `_`); mixing `_`/`_n`, `_0`, gaps, and placeholders outside
parentheses are errors `E_PLACEHOLDER` with position and suggestion.
Captured variables in a placeholder function follow closure rules (§5).

## 5. Variables and closures

- Assignment inside a function assigns the nearest existing binding in
  enclosing scopes, else declares locally. The counter is normative:
  `counter()={ n=0; ()->{ n=n+1; n } }` then `c(),c(),c()` → `1 2 3`.
- A closure sees later mutations of captured bindings (capture by
  reference); `local` creates a shadowing binding captured independently.
- Loop variable: fresh binding per iteration — closures created in a loop
  each capture their own `i`.
- `const` bindings are captured by value effectively (never reassigned);
  captured collections share contents (aliasing rules apply).
- Function declarations in a block are hoisted within that block: direct
  and mutual recursion work regardless of declaration order. Variables are
  not hoisted; reading before assignment is `E_UNDEFINED`.
- Returned closures keep their environment alive as long as reachable.

## 6. Memory: instance arena, guaranteed teardown

`Rc` alone does **not** reclaim cycles at instance drop — corrected. The
architecture is therefore: every heap object (list, dict, closure, cell,
stream) is allocated in an **instance arena** and registered with an
internal ID; values hold `Rc` handles plus arena registration. On instance
teardown, the arena force-clears every registered cell and collection in
registration order, breaking all cycles deterministically, then frees the
arena. Values exposed to the host are either copied out (converted to host
types) or handles explicitly tied to the instance lifetime; using a handle
after teardown is a clean error, never UB. Allocations are accounted in
bytes against the instance limit; exceeding it is `E_MEMORY_LIMIT`.
No absolute no-OOM guarantee is claimed: host allocations, native functions,
and allocator fragmentation remain outside the accounting.

## 7. Numeric edge cases

- `i64::MIN / -1` = `9223372036854775808.0` (float division, exact).
  `i64::MIN // -1` = overflow error `E_OVERFLOW`. `i64::MIN % -1` = `0`
  (special-cased, no overflow).
- Literal `-9223372036854775808`: magnitude `2^63` is accepted only
  immediately under unary minus; bare `9223372036854775808` is `E_LITERAL`.
- `int(float)` truncates toward zero; NaN, infinities, and out-of-range
  values are `E_CONVERT`. `float(int)` may round for |x| > 2^53, documented.
- Negative exponent → float; float power is IEEE 754 `pow`; results may
  differ in last ulp across libm implementations — **cross-architecture
  bit-exactness is guaranteed only for integer arithmetic and +,-,*,/ on
  floats**, not for transcendental functions. Stated, not overpromised.
- `-0.0` is preserved, `-0.0 == 0.0` is true, `str(-0.0)` is `"-0.0"`.
- Reversing a range with step `i64::MIN`: internal representation stores
  direction plus unsigned step magnitude, so reversal never negates
  `i64::MIN`. Such a range has at most 2 elements; `len` stays exact.

## 8. Standard library v1 (signatures and behavior)

Notation: `T→U`, lazy = returns stream/range without consuming, eager =
consumes now. All are pure (no capability) unless marked. Empty behavior
and errors are normative.

| Function | Signature | Empty | Errors | Lazy | Complexity |
|---|---|---|---|---|---|
| `len(x)` | list/dict/str/range→int | 0 | stream: `E_TYPE` | eager | O(1) |
| `count(x)` | iterable→int | 0 | — | eager, consumes stream | O(n) time, O(1) mem |
| `first/last(x)` | iterable→elem | `E_EMPTY` | — | first: early exit | O(1) range/list, O(n) stream last |
| `take(n,x)`/`drop(n,x)` | int,iterable→stream | empty stream | n<0 `E_RANGE` | lazy | O(1) mem |
| `map(f,x)`/`x|f` | func,iterable→same kind* | empty | f errors propagate in order | stream→stream lazy; list/range→list eager | O(n) |
| `filter(p,x)`/`x|?p` | pred,iterable→same kind* | empty | p must return bool `E_TYPE` | as map | O(n), O(1) extra on stream |
| `fold(f,x[,init])` | func,iterable→value | no init: `E_EMPTY` | — | eager | O(n), O(1) extra |
| `sum/product(x)` | numeric iterable→number | 0 / 1 | non-numeric `E_TYPE`, overflow | eager | O(n) |
| `min/max(x)` | iterable→elem | `E_EMPTY` | mixed types `E_TYPE` | eager | O(n) |
| `sort(x)` | list/stream→list | [] | unorderable `E_TYPE` | eager, materializes | O(n log n), O(n) mem |
| `reverse(x)` | list/range/str→same | empty | stream `E_TYPE` | eager list, O(1) range | O(n)/O(1) |
| `unique(x)` | iterable→list | [] | unhashable elem `E_TYPE` | eager, materializes | O(n), O(k) mem |
| `group_by(x,f)` | iterable,func→dict | {} | unhashable key `E_TYPE` | eager, materializes | O(n), O(n) mem |
| `any/all(x,p)` | iterable,pred→bool | false/true | p bool required | early exit | O(k) until decided |
| `keys/values/items(d)` | dict→list | [] | — | eager | O(n) |
| `get(d,k,default)` | dict,key,any→any | default | — | eager | O(1) avg |
| `eq(a,b)` | any,any→bool or mask | — | length mismatch `E_LENGTH` | eager | O(n) |
| `copy(x)` | collection→collection | empty copy | — | eager, shallow | O(n) |
| `type(x)` | any→str | — | — | eager | O(1) |
| `str/int/float/num(x)` | conversions §7 | — | `E_CONVERT` | eager | O(len) |
| `upper/lower/trim(s)` | str→str | "" | — | eager | O(len) |
| `split(s,sep)` | str,str→list[str] | [""] for "" | sep="" `E_RANGE` | eager | O(len); plain split, not CSV |
| `join(list,sep)` | list[str],str→str | "" | non-str elem `E_TYPE` | eager | O(total len) |
| `contains/starts_with/ends_with` | str,str→bool | — | — | eager | O(len) |
| `replace(s,from,to)` | str×3→str | s | from="" `E_RANGE` | eager | O(len) |
| `abs/floor/ceil/round/sqrt` | numeric→numeric | — | sqrt(neg) `E_DOMAIN` | eager | O(1) |
| `is_nan/is_inf(x)` | float→bool | — | non-float `E_TYPE` | eager | O(1) |
| `stdin` | stream[str] value | — | program-from-stdin `E_IO` | lazy | O(longest line) mem, cap. `stdin` |
| `lines(path)` | str→stream[str] | empty stream | missing file `E_IO` operational | lazy | O(longest line), cap. `fs.read` |
| `read(path)`/`write(path,s)` | str→str / str,str→none | "" | `E_IO` operational | eager | O(size), cap. `fs.read`/`fs.write` |
| `list_dir(path)` | str→list[str] | [] | `E_IO` | eager | O(n), cap. `fs.read` |
| `env(name[,default])` | str→str | default or `E_ENV` operational | — | eager | O(1), cap. `env` |
| `args()` | →list[str] | [] | — | eager | O(n), cap. none |
| `run(argv)` | list[str]→dict | — | spawn failure `E_IO` operational | eager | output capped, cap. `process` |
| `exit(code)` | int→never | — | — | — | raises ExitSignal, cap. none |

\* Result kind: map/filter over list → list, over range → list (materialized,
documented), over stream → stream (lazy). Vector operators over range stay
lazy only for `+ - * / ^` elementwise producing a range-like stream;
materialization points are exactly: `sort unique group_by list(x)`,
indexing a stream, `count/sum/fold` consumption.
Mutation during iteration: iterating a list that is mutated by the loop body
is `E_MUTATION` (detected by version counter), never silent skipping.
Early-exit guarantee: `first/any/all/take` stop pulling immediately,
including file streams (file handle closed).

## 9. Security and embedding

- Capability absent from manifest: in CLI with a manifest present, the
  capability is denied (manifest = self-restriction); without manifest, CLI
  grants all; embedded grants only what the host grants. Denial is
  `E_CAPABILITY`, a programming-category error, never recoverable by `??`,
  and propagates immediately with the capability name in the diagnostic.
- Limits: memory bytes, recursion depth (default 1000 frames), fuel/time
  deadline, output size. Exceeding any is a clean structured error.
- `exit(code)` in embedded mode raises an `ExitSignal` returned to the host;
  it **never** terminates the host process. In CLI it sets the exit code.
- `run()`: stdout/stderr captured with a configurable cap (default 16 MiB
  each); exceeding sets `"truncated":true` in the result dict rather than
  growing unboundedly. Killed by signal: `{"code":none,"signal":n,...}`.
  Spawn failure: operational `E_IO`, recoverable by `??`.
- Blocking native calls are the host's responsibility; deadlines are
  cooperative and checked between interpreter steps, not inside natives.
- Instances are strictly separated: no shared globals, no shared arena;
  dropping one cannot affect another.

## 10. Final corrections (2026-12-23, superseding)

### Grammar: single binary level, precedence climbing

The layered `additive`/`sum_expr` duplication is removed. Expressions have
exactly one derivation via normative precedence climbing:

```ebnf
expr        = binary_expr ;
binary_expr = unary { binop unary } ;   (* grouped by table below *)
binop       = "??"|"or"|"and"|comp_op|".."|"+"|"-"|"*"|"/"|"//"|"%"
            | "|" | "|?" ;
unary       = ("-"|"not"|"!") unary | reduction | power ;
reduction   = ("+/"|"*/") power ;
power       = postfix [ "^" unary ] ;
postfix     = primary { "(" [ args ] ")" | "[" subscript "]" } ;
postfix_index = primary "[" subscript "]" ;      (* assignment target *)
call_expr   = IDENT "(" [ args ] ")" ;           (* pipe stage form *)
block_expr  = block ;                            (* block as expression *)
iter_stmt   = IDENT ":" pipe_source ( block | statement ) ;
pipe_source = binary_expr ;  (* stops before ">" emit body: no comparison
                                is consumed, ">" at statement level after
                                the source starts the body *)
```

Precedence (low→high): `??` right · `or` · `and` · comparisons/`in`
non-associative · `..` non-associative (optional second `..` for step) ·
`+ -` left · `* / // %` left · `| |?` left with stage operand only ·
unary/reduction · `^` right · postfix. This yields every canonical form in
§1 with one derivation: pipe binds tighter than `+ - * /` and `..`, so
`a|f+1=(a|f)+1`, `a+b|f=a+(b|f)`, `1..10|f=(1..10)|f`; range bounds are
additive expressions, `1+1..10+1` = `2..11`. Pipe on a scalar is `E_TYPE`
(no implicit collection). Iteration source never consumes a comparison, so
`i:1..10 >i` is unambiguous; a comparison source needs parentheses.
Newlines: ignored inside `()`, `[]`, dict braces, and after operators;
**significant inside block braces** as statement separators. `{a:1}` in
expression position is a dict with key expression `a`; in statement
position `{ a:1..3 >a }` is a block containing an iteration — position
decides, deterministically. Placeholder primary: `"(" expr ")"` becomes a
placeholder function iff it contains placeholders at its top level; call
argument lists are such a group for their arguments; a placeholder with no
enclosing group is `E_PLACEHOLDER`. No method syntax exists in v1:
`get(d,k,default)`, never `d.get(...)`.

### Laziness arbitration: re-iterable lazy sequences

Adopted. Types: `list` (materialized), `range` (lazy, re-iterable),
`seq` (lazy, re-iterable transformation), `stream` (lazy, one-shot).
Map/filter/vector operators: list→list, range/seq→seq, stream→stream.
`list(x)` materializes explicitly. Therefore
`+/(1..1000000000|(_^2))` and `+/(1..1000000000)^2` both consume lazily in
O(1) extra memory and both fail with `E_OVERFLOW` without massive
allocation. Re-iterating a `seq` re-runs its function: side effects repeat,
captured variables are read at iteration time, mutations of a captured list
between iterations are visible; order of effects and first error are
preserved per iteration. `count`, `sum`, `fold` **consume** without
materializing — consumption ≠ materialization. Errors in a lazy sequence
become observable exactly when the failing element is pulled; a stream that
has raised is closed, further pulls are `E_STREAM_CLOSED`; a partially
consumed stream resumes from its position. File-stream capability
(`fs.read`) is checked when `lines(path)` creates the stream and covers its
consumption.

### Memory arena guarantees

The arena registry holds **weak** references plus accounting guards:
temporaries are freed normally when unreachable, slots are reused via a
free list, accounting decrements on actual deallocation. Only objects still
alive at teardown (cycles, host handles) are force-cleared, deterministically.
No `RefCell` borrow is ever held across a user-function or native call;
re-entrant mutation attempts yield `E_REENTRANT`, never a Rust panic.
Cyclic collections: structural equality uses visited pairs (coinductive,
terminates), display and `str()` print `[...]`/`{...}` for the repeated
reference, `copy()` preserves the cycle via memoization, diagnostics never
recurse unboundedly. Long-running allocation tests are part of acceptance,
independent of benchmarks.

### Standard library additions and clarifications

- `list(x)`: iterable→list, materializes, O(n). `append(list,x)`: mutates,
  returns the list, O(1) amortized. `concat(a,b)`: new list or string,
  O(n+m), no mutation. `+` is never concatenation.
- `last_error()`: dict of the last suppressed operational diagnostic
  (`code`, `message`, position) or `none`.
- `count(x)` counts elements; `count_true(mask)` counts `true` values in a
  bool list/seq/stream. `count(eq(a,0))` counts mask elements — documented
  trap, use `count_true(eq(a,0))`.
- `len(str)` counts Unicode code points in O(1): strings store byte length
  and cached code-point count at construction.
- Dict keys: `none`, bool, int, float, str only; lists/dicts/functions are
  `E_KEY_TYPE`. Numeric key coherence: `1` and `1.0` are the same key,
  `-0.0` and `0.0` are the same key, NaN as key is `E_KEY_TYPE`.
