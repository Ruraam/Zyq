# ZYQ Language Specification — Phase 0C (normative draft)

Status: normative draft validated as design base by Rom, 2026-12-23.
English is the normative text; the French translation is synchronized.
Nothing here is implemented yet. "v1" = first interpreter scope.

## 1. Charter

ZYQ ("Zik", `.zyq`, command `zyq`) — *Write less. Run fast.* A generalist,
interpreted, ultra-concise language implemented from scratch in stable Rust,
independent of SPYK. Priorities: programming and calculation, vector/data
processing, scripting and system automation; the embeddable engine is a
fourth, independent use. Design rule: **semantic compression** — every short
construction must remove syntactic noise or expose a whole operation to the
engine; otherwise it is rejected. No mandatory LLVM, JIT, or user-side
compilation. Lightweight, portable, rootless. Build first, performance
benchmarks later; no performance claim without measurement.

## 2. Lexical structure

- Source is UTF-8; core syntax is ASCII. Identifiers: `[A-Za-z_][A-Za-z0-9_]*`
  except reserved `_`, `_1`, `_2`, … (placeholders) and keywords:
  `if else while for in return break continue const true false none and or not`.
- Comments: `#` to end of line. Shebang line ignored.
- Integers: decimal, `_` separators allowed (`1_000_000`). Floats: `1.5`,
  `1e9`, `1.5e-3`. Strings: double quotes, escapes `\" \\ \n \t \r \{`,
  interpolation `"{expr}"`. No single-quote strings in v1.
- Statement separators: newline or `;`. Blocks `{ ... }`; a block's value is
  its last expression statement, or `none`.
- Operators (longest match): `..` `->` `??` `==` `!=` `<=` `>=` `//` `|?`
  and single `+ - * / % ^ < > = ! | ? : , . ( ) [ ] { }`.

## 3. Grammar (EBNF, abbreviated normative)

```ebnf
program     = { statement } ;
statement   = emit | assign | const_decl | func_decl | if_stmt | while_stmt
            | for_stmt | return_stmt | break_stmt | continue_stmt | expr ;
emit        = ">" expr_list ;
assign      = target "=" expr ;
const_decl  = "const" IDENT "=" expr ;
func_decl   = IDENT "(" [ params ] ")" "=" ( expr | block ) ;
if_stmt     = "if" expr block [ "else" ( block | if_stmt ) ] ;
while_stmt  = "while" expr block ;
for_stmt    = IDENT ":" expr statement_or_block ;   (* iteration *)
expr        = coalesce ;
coalesce    = logic_or { "??" logic_or } ;
logic_or    = logic_and { "or" logic_and } ;
logic_and   = comparison { "and" comparison } ;
comparison  = range_expr [ comp_op range_expr ] ;   (* no chaining *)
range_expr  = pipe_expr [ ".." pipe_expr [ ".." pipe_expr ] ] ;
pipe_expr   = additive { ( "|" | "|?" ) pipe_stage } ;
pipe_stage  = call_or_name | placeholder_fn | lambda ;
additive    = multiplicative { ("+"|"-") multiplicative } ;
multiplicative = unary { ("*"|"/"|"//"|"%") unary } ;
unary       = ("-"|"not"|"!") unary | reduction | power ;
reduction   = ("+/" | "*/" ) power ;                (* operand: power level *)
power       = postfix [ "^" unary ] ;               (* right associative *)
postfix     = primary { call_args | index | slice } ;
primary     = literal | IDENT | placeholder | list | dict | "(" expr ")"
            | placeholder_fn | lambda | if_expr | block ;
list        = "[" [ expr { "," expr } ] "]" ;
dict        = "{" [ expr ":" expr { "," expr ":" expr } ] "}" ;
lambda      = IDENT "->" expr | "(" params ")" "->" expr ;
placeholder_fn = "(" expr_with_placeholders ")" ;
index       = "[" expr "]" ;  slice = "[" range_expr "]" ;
```

Ambiguity resolutions (normative):

- `f/a` is **division**, always. Reduction prefix exists only for operators
  (`+/`, `*/`); generic reduction is `fold(f, a)`. Grammar never depends on
  runtime types.
- `{}` is an empty dict in expression position and an empty block in
  statement position; `{"a":1}` dict, `{ stmt }` block. A block whose first
  item is `expr ":"` is a dict — decided by lookahead, documented.
- `:` is iteration after an identifier at statement start, dict separator
  inside `{ }`. No other use in v1.
- Comparison chaining `a<b<c` is a syntax error with suggestion.
- Reduction operand binds at power level: `+/(2..100..2)^2` sums the squares;
  `(+/a)^2` squares the sum; `+/a+1` is `(+/a)+1`.

### Placeholder scope

A parenthesized expression containing placeholders not nested inside an inner
placeholder function, lambda, or block **is** a function: all `_` are the
same argument; `_1`, `_2` are distinct arguments. This includes call
parentheses: in `stdin|?contains(_,"ERROR")` the whole call is the predicate
function; in `split(_," ")[2]` the index applies to the call result, inside
the function. Plain grouping parentheses without placeholders never create a
function: `(2+3)*4` is arithmetic. Nested placeholder groups are separate
functions: `(_+(_*2))` builds a function returning a function (usually a
type error at use). Mixing `_` with `_1`, `_0`, gaps (`_2` alone), and
placeholders outside parentheses are errors with suggestions. `expand`
rewrites `(_*_)` to `x->x*x`.

## 4. Operators: precedence and associativity

High to low: postfix call/index/slice · `^` (right) · unary `- ! not`,
reduction `+/ */` · `* / // %` · `+ -` · pipe `| |?` (left) · range `..`
· comparisons (non-associative) · `and` · `or` · `??` (right).
Wait — pipe vs additive: `a|f+1` must not parse as `a|(f+1)`; pipe binds
**less** tightly than additive on its left operand but a pipe stage is a
single stage expression, so `a|(_*2)+1` is `(a|(_*2))+1`. Range binds less
tightly than pipe: `1..10|f` maps over the range. `-2^2 = -(2^2) = -4`;
`(-2)^2 = 4`; `2^-2 = 0.25` (float result, §7).

Vectorization: arithmetic and comparison operators apply elementwise to
lists/ranges with scalar broadcast; list-list requires equal length (error
otherwise, no recycling). `a|f` maps; `a|?p` filters (predicate must return
bool); `f(a)` passes the whole collection.

## 5. Types and conversions

Dynamic, strict. Types: `none`, `bool`, `int` (i64), `float` (f64),
`str`, `list`, `dict` (insertion-ordered), `range` (lazy), `stream`
(one-shot lazy), `func`. No implicit coercion: `"1"+1`, `1==true`, truthiness
of non-bool are type errors. `int`/`float` mix promotes to float in
arithmetic; comparisons i64/f64 are exact (no precision loss via cast —
implemented by careful comparison, so `9007199254740993 == 9007199254740992.0`
is false). Explicit conversions: `int(x)`, `float(x)`, `str(x)`, `num(s)`
parses int or float, error if invalid. Equality is structural for lists and
dicts; functions compare by identity. Ordering comparisons require both
numeric or both strings.

## 6. Variables, mutability, closures, memory

- `x = expr` declares `x` in the current scope if it does not exist in any
  enclosing scope of the same function; otherwise it assigns the nearest
  existing binding. Block-local new names die with the block. Shadowing an
  outer name requires `local x = expr` (one keyword, explicit).
- `const x = expr`: binding cannot be reassigned; if `x` is a collection its
  contents remain mutable (const is not deep freeze; `freeze` is future).
- Collections are reference values: assignment and argument passing share;
  mutation through one alias is visible through others. `copy(a)` is a
  shallow copy. Copy-on-write is allowed only when unobservable.
- Closures capture bindings by reference (shared cells) for variables that
  are reassigned after capture; never-reassigned captures may be by value —
  unobservable either way, specified by behavior: the counter pattern
  returns 1, 2, 3. Named recursive functions capture themselves through a
  weak reference, so recursion alone creates no cycle.
- Memory: `Rc` reference counting, instances independent and confined to one
  thread in v1. General cycles (a mutable cell holding a closure that
  captures the cell) are the known limitation: they are reclaimed when the
  instance is dropped (instance-scoped allocation), counted against the
  instance memory limit so accumulation becomes a controlled limit error,
  never silent host OOM. A cycle collector is a future extension, not v1.
  Hosts needing indefinite uptime recycle instances or set limits.

## 7. Numerics

- Integer overflow is an error (checked arithmetic), never wraparound.
  `i64::MIN / -1`, `-i64::MIN` likewise.
- `/` always yields float; `//` is floor division, `%` modulo with divisor's
  sign; division/modulo by zero is an error for both int and float (no
  silent infinity from `/` by zero in v1).
- `^`: int^non-negative-int is int (checked); negative exponent yields
  float; `0^0 = 1`; `0^-1` error. Float power follows IEEE 754.
- NaN and infinities arise only from float operations that produce them
  (e.g. `float("inf")` is rejected; `1e308*10` is `inf`); NaN != NaN,
  ordering comparisons with NaN are false; `is_nan`, `is_inf` provided.
  Formatting is deterministic shortest round-trip, identical across
  architectures for the reference implementation.
- Reductions: `+/` of empty is `0`, `*/` of empty is `1`; `fold(f, a)` of
  empty is an error, `fold(f, a, init)` uses init. Order is strictly
  left-to-right sequential in the reference; optimized implementations must
  preserve result and first error exactly (no reassociation of floats).
- Ranges: inclusive, lazy, integer bounds/step evaluated once left-to-right;
  step 0 error; direction mismatch yields empty range; iteration is safe at
  `i64::MAX`/`MIN`; `len` computed in widened arithmetic, error if it
  exceeds i64. `len`, index, `first`, `last`, membership, reversal of a
  range are O(1) time and memory.

## 8. Collections and streams

Lists are heterogeneous, 0-indexed, negative index from the end, slices are
ranges in brackets. Dicts preserve insertion order regardless of hash seed.
Streams are one-shot: re-consuming is an error. Materialization points
(`sort`, `unique`, `group_by`, `list(x)`, indexing a stream) are declared in
library documentation with time/memory complexity; `expand` shows the plan.
Stream processing memory is O(1) in the number of items and O(longest item)
— e.g. line processing is O(longest line), not O(file). Early exit:
`first`, `any`, `all`, `take` stop pulling immediately.

## 9. Errors and `??`

Error categories: **syntax** (never recoverable), **programming** (type,
arity, undefined name, overflow, division by zero, capability denied —
never recoverable by `??`), **operational** (I/O failure, parse/conversion
failure, missing key/index, missing environment variable — recoverable),
**absence** (`none` value). `a ?? b`: if `a` is `none` or raises an
operational error, evaluate `b` lazily and yield it; otherwise yield `a`
without evaluating `b`. The suppressed diagnostic is retained and available
via `last_error()` until the next error; `zyq check` warns on `??` applied
to expressions that cannot fail operationally. Capability denial is
deliberately **not** recoverable: a host's refusal must not be silently
masked. There is no general try/catch in v1; `??` plus `get(k, default)`
cover the concise cases, structured handling is a future extension.

## 10. Standard library (v1 minimal)

Pure: `len count first last take drop sort reverse unique min max sum
product fold map filter any all group_by keys values items get copy type
str int float num upper lower split join trim contains starts_with ends_with
replace is_nan is_inf abs floor ceil round sqrt`.
Streams/files (capability-gated): `stdin` (line stream value), `lines(path)`,
`read(path)`, `write(path, text)`, `list_dir(path)`, `env(name[, default])`,
`args()`, `run(argv_list)` returning `{"code":int,"out":str,"err":str}`
(no shell), `exit(code)`. `split` is a plain separator split, **not** CSV:
quoted fields are a future `csv` extension; corpus examples say so.
Short stream forms adopted: `stdin` value and `lines(path)` replace
`lines()`/`read_lines(path)`. Rejected: `has` alias for `contains`
(alias multiplication), `match(stdin, "ERROR")` (specialized, regex
ambiguity, not composable), implicit line variable (AWK-style hidden state).

## 11. CLI, REPL, calculator mode

- `zyq file.zyq [args...]`: run file; no implicit printing.
- `zyq -e 'expr'`: calculator mode — if the program ends with an expression
  statement whose value is not `none`, print it once. `zyq -e '2+3*4'`
  prints `14`; `zyq -e '+/(2..100..2)^2'` prints `171700`. An explicit `>`
  emit suppresses the implicit print (emit value is `none`): never double.
  Assignments print nothing.
- `zyq` (interactive terminal): REPL, prints each expression value, `_`
  unavailable as "last result" (reserved placeholder) — REPL uses `ans`.
- `zyq -`: program read from stdin; `stdin` stream is then empty and reading
  it is an operational error (code and data cannot share the channel).
- `zyq expand file.zyq`: desugared form plus execution plan.
  `zyq check file.zyq`: static analysis — syntax, scopes, declared and
  potentially-needed capabilities; actually-used capabilities require
  runtime observation and are reported by `--report-capabilities` runs.
- Diagnostics to stderr only; results to stdout. Exit codes: 0 success,
  1 runtime error, 2 usage/syntax error. Broken pipe on stdout: clean,
  silent exit 0 (documented), never a panic. SIGINT: stop, exit 130.

## 12. Capabilities

Manifest header `# requires: fs.read, process` declares **required**
capabilities; the host/user decides **granted**; runtime observes **used**.
Execution receives required ∩ granted; a script can never grant itself
anything, and a manifest also acts as self-restriction. No manifest: CLI
grants the user's full capabilities (script runs as the user, like any
script); embedded grants nothing beyond pure computation unless the host
grants. Native host functions are trusted code outside confinement; fuel
and deadlines govern the interpreter, not a native call in progress; no
side-channel protection is promised.

## 13. v1 vs future

v1: everything above. Future extensions (not v1, no syntax reserved beyond
noted): modules/imports, CSV/JSON, binary streams, regex, cycle collector,
`freeze`, structured try/catch, static type checker, bytecode VM, SIMD,
parallel reductions (only with exact error/order preservation), `compact`
suggestions, Unicode operators. Each must justify itself by real gain in
concision, readability, expressiveness, reliability, or optimizability.
