# ZYQ Language Specification (normative, consolidated)

English is normative; `specification-fr.md` is the synchronized translation.
This document supersedes the historical phase-0 documents in `history/`.
Nothing is implemented yet; "v1" is the first interpreter scope, delivered
in lots (see `roadmap.md` and `test-matrix.md`).

## 1. Charter

ZYQ ("Zik", `.zyq`, command `zyq`) — *Write less. Run fast.* A generalist,
interpreted, ultra-concise language implemented from scratch in stable Rust,
independent of SPYK. Priorities: programming/calculation, vector/data
processing, scripting/system automation; embeddable engine as a fourth use.
Design rule: **semantic compression** — every short construction removes
syntactic noise or exposes a whole operation to the engine. No mandatory
LLVM, JIT, or user-side compilation. Lightweight, portable, rootless.
Build first, benchmarks later; no performance claim without measurement.

## 2. Lexical structure

UTF-8 source, ASCII core syntax. Identifiers `[A-Za-z_][A-Za-z0-9_]*` except
reserved placeholders `_`, `_1`, `_2`, … and keywords: `if else while return
break continue const local true false none and or not in`. Comments `#` to
end of line; shebang ignored. Integers decimal with `_` separators; floats
`1.5`, `1e9`. Strings double-quoted, escapes `\" \\ \n \t \r \{`,
interpolation `"{expr}"` with nesting. No method syntax: `get(d,k,default)`,
never `d.get(...)`. `+/` and `*/` are single tokens only in prefix position
(previous token cannot end an expression); elsewhere `+` `/` are separate,
so `a+/b` is a syntax error, never a reduction. Newlines are ignored inside
`()`, `[]`, dict braces, and after binary operators/commas/`|`/`|?`/`??`/
`..`/`=`; they are **significant inside block braces** as separators.

## 3. Grammar

```ebnf
program      = [ separators ] [ statement { separators statement } ]
               [ separators ] ;
separators   = ( NEWLINE | ";" ) { NEWLINE | ";" } ;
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
iter_stmt    = IDENT ":" pipe_expr ( block | statement ) ;
return_stmt  = "return" [ expr ] ;
break_stmt   = "break" ;
continue_stmt = "continue" ;
assign_or_expr = target "=" expr | expr ;
target       = IDENT | postfix_index ;
postfix_index = primary "[" subscript "]" ;
block        = "{" [ separators ] [ statement { separators statement } ]
               [ separators ] "}" ;
expr         = coalesce ;
coalesce     = logic_or [ "??" coalesce ] ;            (* right assoc *)
logic_or     = logic_and { "or" logic_and } ;
logic_and    = comparison { "and" comparison } ;
comparison   = additive [ comp_op additive ] ;         (* non-associative *)
comp_op      = "=="|"!="|"<"|"<="|">"|">="|"in" ;
additive     = product { ("+"|"-") product } ;
product      = pipe_expr { ("*"|"/"|"//"|"%") pipe_expr } ;
pipe_expr    = range_expr { ("|" | "|?") pipe_stage } ;
(* Layering is normative: additive combines products, product combines
   pipe expressions, a pipe applies stages to a whole range source.
   Arithmetic after a pipe therefore keeps ordinary precedence. *)
pipe_stage   = IDENT | placeholder_fn | lambda
             | call_expr { "[" subscript "]" } ;
call_expr    = IDENT "(" [ args ] ")" ;
range_expr   = bound_expr [ ".." bound_expr [ ".." bound_expr ] ] ;
bound_expr   = bound_product { ("+"|"-") bound_product } ;
bound_product = unary { ("*"|"/"|"//"|"%") unary } ;
               (* arithmetic only: no pipe, no range, no comparison *)
unary        = ("-"|"not"|"!") unary | reduction | power ;
reduction    = ("+/" | "*/") power ;
power        = postfix [ "^" unary ] ;                 (* right assoc *)
postfix      = primary { "(" [ args ] ")" | "[" subscript "]" } ;
args         = expr { "," expr } ;
subscript    = range_expr | expr ;   (* range syntax = slice *)
primary      = literal | IDENT | placeholder | list | dict | "(" expr ")"
             | placeholder_fn | lambda | if_expr | block_expr ;
block_expr   = block ;
list         = "[" [ expr { "," expr } ] "]" ;
dict         = "{" [ expr ":" expr { "," expr ":" expr } ] "}" ;
lambda       = IDENT "->" expr | "(" [ params ] ")" "->" ( expr | block ) ;
placeholder_fn = "(" expr ")" ;  (* containing placeholders, §5 *)
if_expr      = "if" expr block "else" block ;
literal      = INT | FLOAT | STRING | "true" | "false" | "none" ;
placeholder  = "_" | "_" [1-9] { [0-9] } ;  (* contextual, §5 *)
```

Syntactic nesting is bounded by a shared recursion budget of 128
(expressions, parentheses, lists, dicts, calls, unary chains, powers,
blocks, statements, else-if chains and interpolations). Exceeding it is
`E_SYNTAX` at the offending token, never a panic or a stack overflow. The
default limits assume at least 8 MiB of stack for an embedding host; a
host with a smaller stack must lower the call-depth budget and cannot
claim the same guarantees.

Separator rule (normative): two ordinary statements require at least one
separator; leading/trailing separators are allowed. `x=1 y=2` and `>1 2`
are syntax errors `E_SYNTAX` at the second statement start.

### Reading algorithm for ranges and pipes (normative)

The grammar above is deterministic because `bound_expr` is greedy inside a
pipe source and contains no pipe or range:

1. A pipe source is a `range_expr`: an arithmetic `bound_expr`, optionally
   followed by `.. bound_expr` and `.. bound_expr` (step).
2. Pipe stages then apply to the whole source.
3. `product` combines pipe expressions with `* / // %`, `additive`
   combines products with `+ -`: arithmetic after a pipe keeps ordinary
   precedence, so `a|(_*2)*2+1` on `[2,4,6]` is `[9,17,25]`, never
   `(a|(_*2))*(2+1)`.

Canonical forms, each with exactly one derivation:

| Expression | Canonical |
|---|---|
| `1..10\|f` | `(1..10)\|f` |
| `1..10..2\|f` | `(1..10..2)\|f` |
| `1+1..10+1` | `2..11` (bounds are arithmetic) |
| `a+b\|f` | `a+(b\|f)` |
| `a\|f+1` | `(a\|f)+1` |
| `a\|f*2+1` | `((a\|f)*2)+1` |
| `a\|f/2-1` | `((a\|f)/2)-1` |
| `a\|f-2-1` | `((a\|f)-2)-1` |
| `a\|f+2*3` | `(a\|f)+(2*3)` |
| `a\|f*2+3\|g` | `((a\|f)*2)+(3\|g)` |
| `1+1..10+1\|f` | `(2..11)\|f` |
| `a*b\|f` | `a*(b\|f)` |
| `a\|f*b` | `(a\|f)*b` |
| `a\|f\|g` | `(a\|f)\|g` |
| `+/(2..100..2)^2` | `+/((2..100..2)^2)` = 171700 |
| `(+/a)^2` | square of the sum |
| `-2^2` / `2^-2` / `2^3^2` | -4 / 0.25 / 512 |
| `a??b??c` | `a??(b??c)`, lazy |
| `i:1..10 >i` | iterate `1..10`, body `>i` (source never eats a comparison) |

Pipe on a scalar is `E_TYPE`. `{a:1}` in expression position is a dict; in
statement position `{ a:1..3 >a }` is a block with an iteration. Slice is
grammatical (`a[1..3]`); index vs mask share `a[expr]` grammar and differ
by value type (int/str index, bool-list mask), documented semantics.

## 4. Types, equality, vectorization

Dynamic strict. Types: `none bool int(i64) float(f64) str list dict range
seq stream func`. No implicit coercion, no truthiness. Int/float arithmetic
promotes to float; i64/f64 comparisons are exact. Conversions explicit:
`int float str num`. `==`/`!=` are **structural**, always scalar bool,
length mismatch `false`, dicts order-insensitive, `1==1.0` true,
`1==true` type error, NaN != NaN. Ordering comparisons are **vectorized**
(`a>2` mask, `a>b` elementwise, equal lengths required). `eq(a,b)` is
elementwise equality mask. Arithmetic vectorizes with scalar broadcast;
list-list requires equal length, no recycling. `a|f` maps, `a|?p` filters
(bool predicate), `f(a)` passes the whole collection. `x in coll` → bool.

## 5. Placeholders: deterministic algorithm

A parenthesized group forms an implicit function **iff** it is in a
function-forming position: a pipe stage, an argument of a higher-order
primitive (`map filter fold group_by any all sort_by find_first`), an
assignment/return value,
or a call group in pipe-stage position (`contains(_,"ERROR")`). Inside such
a group, placeholders bind to it unless they occur inside a nested
function-forming group, lambda, or block. Grouping parentheses elsewhere
never form a function.

| Source | Expand |
|---|---|
| `(_*_)` | `x->x*x` |
| `(_1-_2)` | `(x,y)->x-y` |
| `((_+1)*2)` | `x->(x+1)*2` (inner parens group only) |
| `(_+(_*2))` | `x->x+(x*2)` (inner parens group only) |
| `contains(_,"ERROR")` | `x->contains(x,"ERROR")` |
| `split(_," ")[2]` | `x->split(x," ")[2]` |
| `a|(_+sum(b|(_*2)))` | `map(x->x+sum(map(y->y*2,b)), a)` |

All `_` are one argument; `_1`,`_2` distinct. Mixing, `_0`, gaps, and
placeholders with no enclosing function-forming group are `E_PLACEHOLDER`
with position and suggestion.

## 6. Variables, closures, memory

`x=expr` assigns the nearest existing binding in enclosing scopes, else
declares locally; `local x=expr` shadows explicitly; `const x=expr` cannot
be reassigned (collection contents stay mutable). Collections are reference
values: assignment/arguments share, mutation visible through aliases.
`copy(x)` is shallow: new top collection, elements shared — except a direct
self-reference to the copied root, which points to the copy; indirect
cycles through nested collections still reference the original nested
objects. Mutating the copy's top level never affects the original; mutating
a shared nested element affects both. Closures capture by reference; the
counter returns 1 2 3; loop variable is fresh per iteration; function
declarations are hoisted in their block (mutual recursion), variables are
not. Because captures are by reference, a name declared later in an
enclosing scope (`f()=x` then `x=1`) is visible when `f` is called after
that declaration; calling before is `E_UNDEFINED`. `check` accepts such
forward captures when the name is declared somewhere in the program, and
reports names declared nowhere. Memory: instance arena with **weak** registry and accounting guards —
temporaries freed normally, slots reused, only objects alive at teardown
(cycles, host handles) force-cleared deterministically. No `RefCell` borrow
held across user/native calls; re-entrancy is `E_REENTRANT`, never a panic.
Cyclic collections: equality by visited pairs, display `[...]`/`{...}`,
copy as above, diagnostics bounded. Arena registration is amortized O(1)
(periodic scan plus a free list). An optional per-instance memory limit is
accounted approximately over registered heap objects and cumulative
temporary native buffers (nested materializations add up, buffers are
released on drop); exceeding it is a structured `E_MEMORY`, with no
absolute anti-OOM guarantee.

## 7. Numerics

Overflow is `E_OVERFLOW`, never wraparound. `/` yields float; `//` floor
division; `%` divisor's sign; division/modulo by zero `E_DIVZERO` (int and
float). `^`: int^non-negative-int checked int, negative exponent float,
`0^0=1`, `0^-1` error. `i64::MIN/-1=9223372036854775808.0`,
`i64::MIN//-1` overflow, `i64::MIN%-1=0`. Literal magnitude `2^63` only
under immediate unary minus. `int(float)` truncates, NaN/inf/out-of-range
`E_CONVERT`. NaN/inf only from float ops (`inf` is never a literal:
non-finite float literals are `E_LITERAL`); `-0.0` preserved, equals `0.0`,
prints `"-0.0"`. Bit-exactness guaranteed for integer arithmetic and float
`+ - * /`, not transcendentals. Reductions left-to-right; `+/` empty 0,
`*/` empty 1, `fold(f,x)` empty `E_EMPTY`. Ranges inclusive, lazy, bounds
evaluated once, step 0 `E_RANGE`, direction mismatch empty, safe at i64
extremes, reversal never negates `i64::MIN` (direction + unsigned step).
`len`/index/`first`/`last`/membership/reverse of a range are O(1).

## 8. Collections, sequences, streams

`list` materialized; `range` lazy re-iterable; `seq` lazy re-iterable
transformation; `stream` lazy one-shot. Map/filter/vector ops: list→list,
range/seq→seq, stream→stream; `list(x)` materializes. Both
`+/(1..1000000000)^2` and `+/(1..1000000000|(_^2))` consume in O(1) extra
memory and fail `E_OVERFLOW`. Re-iterating a `seq` re-runs its function:
side effects repeat, captures read at iteration time, first error preserved
per iteration. `count/sum/fold` consume without materializing. Lazy errors
are observable when the failing element is pulled. Stream ownership: a
stream value is a shared handle; `first(s)` pulls one element and leaves
`s` open — a second `first(s)` returns the next element. `take/any/all`
pull only what they need and leave the remainder. Resources close on
exhaustion, on error (`E_STREAM_CLOSED` afterwards), or when the last
reference is dropped — so a temporary `lines(path)` in a pipeline closes
after early exit, while a stored stream stays open. Mutation during list
iteration is `E_MUTATION`; reassigning the variable does not affect the
ongoing iteration. Dicts preserve insertion order; keys are
none/bool/int/float/str, `1`=`1.0` same key, `-0.0`=`0.0`, NaN `E_KEY_TYPE`.
Key identity is type-first: `true` and `1` are distinct keys; within
numbers the exact comparison above applies.
Stream memory O(1) in items, O(longest item).

Indexing: `a[i]` is 0-based. For `list`, `range` and `str`, a negative `i`
counts from the end (`-1` is the last element) and any index outside the
collection is `E_INDEX`; list and range indexing stay O(1), including at
i64 extremes. A lazy `seq` has unknown length: a negative index on a seq is
`E_INDEX` (materialize with `list(s)` first), while a non-negative index
pulls at most `i+1` elements. Slices (`a[r]` with a range) require
non-negative bounds in v1 (`E_RANGE` otherwise); out-of-range positive
bounds are clamped to the valid index interval. Further slice semantics
are specified before being extended.

Line streams: `stdin` and `lines(path)` yield lines without their `\n` or
`\r\n` terminator; empty lines are yielded and a final line without a
terminator is still yielded. Invalid UTF-8 is an operational `E_IO`, and a line longer than 8 MiB is
also an operational `E_IO` (bounded line memory).
`lines` opens lazily on the first pull, so `s=lines("absent") ?? []` keeps a
stream whose later consumption fails, while
`n=count(lines("absent")) ?? 0` recovers the `E_IO` at pull time. A stream
is a one-shot shared handle: `take(0,s)` pulls nothing and `first(s)` twice
returns two successive elements. Resources close on exhaustion, on error
(`E_STREAM_CLOSED` afterwards), or when the last reference is dropped.
This holds for derived `map`/`filter`/`take`/`drop` chains too: an error
closes the derived stream and releases its source chain, while the source
stays open as long as another reference keeps it alive.
`zyq -` reads the program from stdin, so the `stdin` stream is then
unavailable (`E_CAPABILITY`). The host decides the path policy: the v1 CLI
implements no path sandbox and OS permissions apply; a capability manifest
restricts capability classes only. Direct arithmetic on a stream is
`E_TYPE` in v1 (not fused); use a pipe stage such as `s|(_+1)`.

## 9. Errors and `??`

Categories: syntax and programming (type, arity, undefined, overflow,
div-zero, capability denied) never recoverable; operational (I/O,
conversion, missing key/index/env) and `none` recoverable by `a ?? b`,
lazy fallback, suppressed diagnostic via `last_error()`. No try/catch in v1.
Diagnostics: stable code, span, message, suggestion; text and JSON.
Span convention: 1-based line and column, column counted in Unicode code
points, start/end UTF-8 byte offsets (end exclusive), end-of-file errors
point at the position after the last character, nested-expression errors
point at the innermost offending subexpression. Deferred stream errors are
located at the span of the expression that created the stream when it has
one (for example `lines(path)`), otherwise at the span of the consuming
call (for example `count(stdin)`); `E_STREAM_CLOSED` follows the same rule.

## 10. Standard library v1

Semantics: `count` counts elements, `count_true` counts
true in a mask; `append(list,x)` mutates and returns the list; `concat`
pure; `+` is never concatenation; `split` is plain split, not CSV;
`len(str)` code points O(1) via cached length; See the normative table below; this specification is self-contained. Capability-gated:
`stdin` (line stream), `lines(path)`, `read`, `write`, `list_dir`, `env`,
`args`, `run(argv)` → `{"code","out","err"}` no shell, output capped with
`"truncated"`, signal as `{"code":none,"signal":n}`, spawn failure
operational; `exit(code)` raises `ExitSignal` in embedded mode, never kills
the host.


| Function | Class | Signature | Empty | Errors | Lazy | Complexity |
|---|---|---|---|---|---|---|
| `len` | pure | list/dict/str/range→int | 0 | stream `E_TYPE` | eager | O(1) |
| `count` | effect-dependent | iterable→int | 0 | source errors | consumes | O(n), O(1) mem |
| `count_true` | effect-dependent | mask→int | 0 | non-bool `E_TYPE` | consumes | O(n), O(1) mem |
| `first`/`last` | effect-dependent | iterable→elem | `E_EMPTY` | source errors | early exit / consumes | O(1) range/list |
| `take`/`drop` | effect-dependent | int,iterable→seq/stream | empty | n<0 `E_RANGE` | lazy | O(1) mem |
| `map`/`filter` | effect-dependent | func,iterable→list/seq/stream | empty | fn errors in order | seq/stream lazy | O(n) |
| `fold` | effect-dependent | func,iterable[,init]→value | no init `E_EMPTY` | fn errors | consumes | O(n), O(1) extra |
| `sum`/`product` | effect-dependent | numeric iterable→number | 0 / 1 | `E_TYPE`, overflow | consumes | O(n) |
| `min`/`max` | effect-dependent | iterable→elem | `E_EMPTY` | mixed `E_TYPE` | consumes | O(n) |
| `sort` | effect-dependent | iterable→list | [] | unorderable `E_TYPE` | materializes | O(n log n) |
| `reverse` | pure | list/range/str→same | empty | stream `E_TYPE` | eager, O(1) range | O(n)/O(1) |
| `unique` | effect-dependent | iterable→list | [] | unhashable `E_TYPE` | materializes | O(n), O(k) mem |
| `group_by` | effect-dependent | iterable,func→dict | {} | unhashable key | materializes | O(n) |
| `any`/`all` | effect-dependent | iterable,pred→bool | false/true | pred bool required | early exit | O(k) |
| `keys`/`values`/`items` | pure | dict→list | [] | — | eager | O(n) |
| `get` | pure | dict,key,default→any | default | — | eager | O(1) avg |
| `eq` | pure | any,any→bool/mask | — | length `E_LENGTH` | eager | O(n) |
| `copy` | pure | collection→collection | empty copy | — | eager, shallow §6 | O(n) |
| `list` | effect-dependent | iterable→list | [] | source errors | materializes | O(n) |
| `append` | **mutating** | list,any→list | — | non-list `E_TYPE`, `E_MUTATION` in iteration | eager | O(1) amortized |
| `concat` | pure | list/str pair→same | identity | mixed `E_TYPE` | eager | O(n+m) |
| `type`/`str`/`int`/`float`/`num` | pure | conversions §7 | — | `E_CONVERT` | eager | O(len) |
| string functions | pure | §10 list | per function | `E_RANGE` empty separator | eager | O(len) |
| math functions | pure | numeric→numeric | — | `E_DOMAIN` | eager | O(1) |
| `last_error` | **engine-state** | →dict/none | none | — | eager | O(1) |
| `stdin`/`lines`/`read`/`write`/`list_dir`/`env`/`run` | capability | §10 | per function | `E_IO`, `E_CAPABILITY` | lines/stdin lazy | documented §8/§10 |
| `args` | engine-state | →list[str] | [] | — | eager | O(n) |
| `exit` | engine-state | int→never | — | — | — | ExitSignal embedded |

Host functions: `read(path)` returns the whole file as a string;
`write(path,text)` creates or truncates then writes, and is **not atomic**;
`list_dir(path)` returns the sorted entry names; `env(name)` returns the
variable or an operational `E_ENV`. `run(argv)` spawns without a shell and
returns `{"code","out","err"}`, plus `"signal"` when the child is signalled
and `"truncated":true` when a channel exceeded the 1 MiB capture limit; the
child's stdin is empty and both channels are drained concurrently. Spawn
failure is operational. `exit(code)` terminates the CLI process; embedded
instances raise `E_EXIT` until the public ExitSignal API (lot 4).
Capability names are `fs.read`, `fs.write`, `env`, `args`, `stdin` and
`process.run`.

Function classes are normative metadata for future optimization and
pipeline fusion: pure, mutating, engine-state, capability, and
effect-dependent (effects inherited from function/stream arguments).
No optimization is authorized by this classification alone.

## 11. CLI and capabilities

`zyq file.zyq`: no implicit print. `zyq -e 'expr'`: prints final expression
value once if not `none`; explicit `>` never doubles. REPL prints each
expression, last result `ans`. `zyq -`: program from stdin, `stdin` stream
unavailable. `zyq expand`: desugared form + plan. `zyq check`: static
syntax/scopes/capabilities; used capabilities need runtime observation.
Diagnostics stderr, results stdout, exit 0/1/2, broken pipe clean exit 0,
SIGINT 130. Capabilities required/granted/used are distinct; execution gets
required ∩ granted, and nothing is granted by default in any mode. The CLI
grants explicitly with `--allow` (repeatable, CSV) or `--allow-all`;
`--deny` (repeatable, CSV) always wins. A manifest only restricts and never
grants; an explicit `--manifest` takes priority over the adjacent
`<script>.manifest`, and a manifest error never falls back silently. `--`
separates CLI options from program arguments. Reading the script and its
manifest is program loading, not the program's `fs.read` capability. Native
host functions are trusted, outside confinement; deadlines are cooperative.
Instances are strictly separated.

CLI resource options: `--fuel <n>`, `--memory <bytes>`, `--deadline <ms>`
and `--run-timeout <ms>` apply to execution modes (run and REPL). Values are
strictly validated unsigned integers; a missing or invalid value is a usage
error (exit 2), never a silent fallback. `--run-timeout` kills and reaps the
direct child on expiry and returns an operational, recoverable `E_TIMEOUT`;
descendants are not signalled and may keep pipes open (documented limit).
SIGINT and broken-pipe behavior are unchanged. In the REPL, `--fuel` and
`--deadline` are re-applied before each entry: the budget is per entry,
not per session. The `--run-timeout` deadline is computed before the
direct child is spawned, so spawn time is inside the timeout budget;
expiry is checked before a finished child status is accepted, so a
`--run-timeout 0` (already expired at spawn) times out even an
immediately finished child.

`--json` renders diagnostics as JSON on stderr: `code`, `message`,
`phase`, `span` (UTF-8 offsets plus 1-based line and code-point columns)
and `suggestion`. `--manifest <file>` loads an explicit manifest
(whitespace or comma separated, `#` comments); for script runs the adjacent
`<script>.manifest` is auto-loaded as a restriction when no explicit one is
given. Without any allow option nothing is granted; embedded instances
grant nothing unless the host does. A manifest only restricts: a script
never grants itself anything. Required, granted and used capabilities are
distinct.

`zyq expand` prints the desugared form and an execution plan: statically
proved properties are tagged `static`, value-dependent ones
`value-dependent`, and complexity is `unknown` when it cannot be
determined. A primitive name redefined by the program is treated as
value-dependent, and complexity is the real one or unknown, never
guessed. It never executes the program. `zyq check` analyzes syntax,
scopes and declared capabilities without executing anything; capabilities
actually used are only observable at run time. Both accept a file, `-e`
or `-`. `check` exits 0 when clean and 2 when it reports diagnostics (1 for
usage/I/O). With no argument on a terminal, `zyq` starts a REPL
(`--repl` forces it): each expression is printed, the last non-`none`
result is `ans`, errors keep the session and its state, and incomplete
multi-line input is continued. In the REPL `stdin` is reserved for the
REPL input. Incomplete input at end of input is an error (exit 2), and a
diagnostic keeps the source of the entry that defined the failing
function, so spans and excerpts never mix entries.

Embeddable API: `Engine` is an instance with no global state.
`eval_source` returns a value or an `ExitSignal`; `exit(code)` is always
handed back to the host and never terminates it (the CLI chooses to exit).
`to_host_value` gives an owned copy (collections copied, lazy values
opaque, cycles marked), so no handle can dangle. Capabilities are granted
by the host only. Host native functions are trusted code outside the
confinement boundary; re-entering `run` is `E_REENTRANT`, never a panic.
Optional cooperative fuel, deadline and approximate memory limit stop
runaway programs with `E_FUEL`/`E_DEADLINE`/`E_MEMORY`;
`set_deadline_after` never extends or erases an existing deadline (only an
earlier candidate tightens it, and an unrepresentable candidate leaves it
untouched); `set_deadline` is the explicit replacement. The budget is
re-checked at the start of every evaluation and on every
stream/collection element, and memory checks include materializations in
progress. Blocking native calls are not preempted. The call-depth budget is configurable. Value
traversal for formatting, structural equality and host conversion is
depth-bounded; exceeding it is `E_DEPTH`. Without a terminal and without `--repl`, `zyq` prints usage and
exits 2.

## 12. Future extensions

Modules, CSV/JSON, binary streams, regex, cycle collector, `freeze`,
try/catch, static checker, bytecode VM, SIMD, parallel reductions under
exact preservation, `compact`, Unicode operators. Each must justify a real
gain. Not v1.

Portability: Rust 1.85.1 minimum (edition 2021). Qualified: Linux ARM64
(Termux/PRoot-style userspace and native static musl), Linux x86-64 under
QEMU. Not qualified: Bionic-native Android, ARMv7, Windows (not
announced). A static musl build links libc statically; it does not remove
libc.
