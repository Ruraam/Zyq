# ZYQ — Phase 2B specification: JSON and standard library extension

Status: normative proposal, validated scope by Rom on 2026-12-23.
English is normative; the French translation is synchronized.
No implementation before joint audit and Rom's explicit validation.
The 204 phase-1 tests, backward compatibility, and the independence of
other Ruraam projects are preserved. Only real ZYQ syntax is used
(`and`, never `&&`).

## Decisions and exclusions

Decisions: 24 new functions in five sub-lots (B1–B5); strict refusals
instead of silent conversions; `find_first` returns the value or
`none` (ambiguity documented); `sign(NaN)` is `E_DOMAIN`; `min`/`max`
keep collection signatures only; `bool` and `range` postponed.
Exclusions: CSV, HTTP, network, regex, modules, dates, cryptography
(except the unkeyed SHA-256 digest of B6),
concurrency, new syntax, advanced error handling, VM, performance
optimizations. No `to_upper`/`to_lower` aliases.

Every primitive documents: signature, accepted and returned types,
empty-input behavior, errors and positions, time/memory complexity,
lazy or materializing character, required capabilities, respect of
fuel/deadline/memory limits, compatibility with `expand`, `check`,
and JSON diagnostics. Errors are structured diagnostics with spans;
operational errors are recoverable by `??`, programming errors and
capability refusals are not.

## B1 — Native JSON

`from_json(str)`, `to_json(value)`, `to_json_pretty(value)`.
Rust stable, no external dependency. RFC 8259 conformance.

- Mapping: JSON `null` ↔ ZYQ `none`; `true/false` ↔ bool; strings ↔
  str; arrays ↔ list; objects ↔ dict with insertion order preserved.
- Numbers: integers representable in i64 are preserved exactly, even
  beyond 2^53 (JavaScript interoperability limits documented);
  integers outside i64 are an explicit error, never a silent rounding;
  non-integer numbers become float; non-finite results are refused.
- `to_json`: non-string dict keys are refused explicitly, never
  converted; cycles are a structured error; NaN and infinities are
  refused, never replaced by `null`; depth, memory, fuel, and deadline
  limits are respected; output is compact, keys in insertion order.
- `to_json_pretty`: two-space indentation by default, same refusals.
- `from_json`: duplicate keys are refused; invalid JSON is an
  operational error recoverable by `??`, with position; Unicode and
  escapes per RFC 8259, including surrogate pairs; trailing content
  after the top-level value is an error.
- Round-trip: `from_json(to_json(v))` equals `v` for every accepted
  value; `to_json(from_json(s))` is canonical compact form.
- Complexity: O(n) time and memory for the produced value, except
  duplicate-key detection: with the current linear key search it can
  become quadratic on large objects. The implementation must either
  use a temporary index during parsing or document the real
  complexity in `expand`; this lot does not rewrite dictionaries.
  No capability required (pure functions on strings/values).
- Error codes: invalid JSON, duplicate keys, and out-of-range numbers
  are data errors, `E_JSON`, operational and recoverable by `??`,
  positioned at the offending offset. Non-serializable values (cycles,
  NaN, infinities, non-string keys) are `E_JSON` programming errors,
  not recoverable. Resource limits keep their own codes (`E_DEPTH`,
  `E_MEMORY`, `E_FUEL`, `E_DEADLINE`), never recoverable.
  Implementation convention: a `from_json` diagnostic points its span at
  the `from_json(...)` call while the message carries the exact offending
  JSON byte offset. Duplicate keys are detected with a temporary index
  during parsing (O(n) average); dictionaries themselves are unchanged.
  Values with no JSON form (range, seq, stream, function) are refused with
  `E_JSON`.

## B2 — Strings

Existing functions kept: `split join trim contains starts_with
ends_with replace upper lower len`.

- `trim_start(str)`, `trim_end(str)`: remove leading/trailing
  whitespace (same definition as `trim`). O(n).
- `find(str, substring)`: first position as a 0-based index in Unicode
  code points, consistent with `len(str)` and indexing; `none` if
  absent; empty substring returns 0. O(n·m) worst case, documented.
- `repeat(str, n)`: `n` integer; `repeat(str,0)` is `""`; negative
  `n` is `E_RANGE`; size and memory budget are checked before
  allocation; overflow of the resulting size is `E_OVERFLOW` or
  `E_MEMORY`, never a partial allocation.

## B3 — Collections

Existing primitives kept, including `sort unique reverse group_by
take drop first last len count map filter fold keys values items get
copy`.

- `sort_by(coll, fn)`: stable sort; the key function is evaluated
  exactly once per element; keys must be mutually comparable under the
  same rules as `sort`, otherwise a structured type error; input is
  not mutated; materializing, O(n log n) comparisons, O(n) memory.
- `flatten(coll)`: flattens only immediate sub-lists, one level.
  Non-list elements are kept unchanged: no recursion, no string
  decomposition, no implicit consumption of nested streams. Input
  kinds: list → materialized list; range/`seq` → lazy `seq`; stream →
  lazy single-use stream; other types → `E_TYPE`.
  `flatten([1,[2,3],4])` is `[1,2,3,4]`. Only the outer container is
  traversed: a stream element is kept as a shared handle, without
  pulling, duplication, reset, or materialization — `flatten(stream)`
  lazily transforms the outer stream, `flatten([stream])` keeps the
  inner stream intact; consuming it requires an explicit operation
  such as `list(s)`. Nested ranges, `seq`, strings, and dictionaries
  are likewise kept unchanged. Order, aliasing of kept values,
  deferred errors, and resource budgets are preserved. No
  `flatten_deep`, no implicit recursion, no automatic stream merging.
  `expand` states this semantics.
- `zip(a, b)`: pairs `[x, y]` element by element; `E_LENGTH` as soon
  as a length difference is observed — immediately for collections of
  known length, deferred for streams; consumption of one extra
  element from the longer side, when it happens, is documented.
  Lazy on streams/sequences; no unjustified materialization. Lists,
  ranges, sequences and streams are accepted in both positions: if at
  least one operand is a stream, the result is a lazy one-shot stream;
  otherwise the rules above apply. No silent truncation and no implicit
  materialization.
- `enumerate(coll)`: pairs `[index, value]`, 0-based; lazy on
  streams and sequences.
- `find_first(coll, predicate)`: first matching element, stopping
  immediately; `none` if none matches; predicate must return bool,
  otherwise a structured type error. **Documented ambiguity**: a match
  whose value is `none` is indistinguishable from no match; exclude
  `none` in the predicate when that distinction matters. No extra
  structure is introduced for this case.

B3 primitives charge traversals, copies and collection snapshots to the
cooperative budget with a bounded granularity (256 elements); temporary
buffers are released and not accounted afterwards. Memory accounting is
approximate and no absolute anti-OOM guarantee is claimed.

## B4 — Files and paths

- `append_file(path, text)`: appends text at end of file, creating it
  if absent; requires `fs.write`; non-atomic like `write`, documented.
- `exists(path)`, `is_file(path)`, `is_dir(path)`: require `fs.read`;
  absent path returns `false`; operational errors (permission, I/O)
  are distinguished from absence and from capability refusal
  (`E_CAPABILITY`, never recoverable).
- `basename(path)`, `dirname(path)`, `join_path(parts)`: purely
  lexical, no filesystem access, no capability. `join_path` takes a
  list of strings. Absolute components, empty paths, separators, and
  relative paths are specified in the corpus; behavior follows the
  host path rules of the platform, documented per platform.
  Unix lexical rules (documented): `.` and `..` are ordinary components and
  are never resolved; repeated separators are not normalized.
  `basename("/a/b/")` is `b`, `basename("/")` is `/`, `basename("")` is
  empty. `dirname("a")` is `.`, `dirname("/a")` is `/`, `dirname("")` is
  `.`, `dirname("a//b//")` is `a`. `join_path` joins with one `/`, an
  absolute component resets the result, an empty non-first component
  leaves a trailing separator, and `join_path([])` is empty. Only a real
  list of strings is accepted: streams and other iterables are never
  consumed implicitly.
- No deletion, renaming, permission change, or recursive writing in
  this lot.

## B5 — Mathematics

Existing functions kept: `abs floor ceil round sqrt sum product
is_nan is_inf`. No silent change of return types or numeric rules.
`min([a,b])` / `max([a,b])` are kept; no redundant binary overload.

- `clamp(value, min, max)`: `E_RANGE` if `min > max`, no automatic
  inversion; NaN in any argument is `E_DOMAIN`; int/float comparisons
  are exact beyond 2^53, as elsewhere in the language.
- `sign(n)`: -1, 0, or 1; `sign(-0.0)` and `sign(0.0)` return 0;
  infinities return -1 and 1; `sign(NaN)` is `E_DOMAIN` (the numeric
  type is valid, the value is outside the domain).
- `mean(coll)`: float result; `E_EMPTY` on empty collection; `E_TYPE`
  on a non-number element; consumes its collection exactly once (streams
  without materializing), O(1) auxiliary memory. Each element is
  converted to f64, accumulated sequentially left-to-right starting from
  `0.0`, then divided by the element count. IEEE 754 is applied strictly:
  no reassociation, no stabilization, no artificial finite result.

  | Input | Result |
  |---|---|
  | empty | `E_EMPTY` |
  | non-number element | `E_TYPE` |
  | any NaN | NaN (propagated) |
  | one infinity sign only | that infinity is preserved |
  | both `+inf` and `-inf` | NaN |
  | finite inputs whose accumulation overflows | the IEEE result (usually infinity), documented, never a stabilized finite value |
  | finite accumulation that overflows to an infinity, then an infinity of the opposite sign | NaN (IEEE: `inf + (-inf)`) |
  | otherwise | accumulated sum / count |

  `mean([1e16,1,-1e16])` is `0.0` (the `1` is lost in the left-to-right
  accumulation), never a re-associated value.
- `gcd(a, b)`: integers only; result non-negative; `gcd(0,0)=0`;
  widened intermediate computation; `E_OVERFLOW` if the result
  exceeds i64.
- `lcm(a, b)`: integers only; result non-negative; zero if either
  argument is zero; widened intermediates; `E_OVERFLOW` beyond i64.

## Transversal rules

- Fuel, deadline, and memory limits apply inside every new primitive,
  including internal traversals and materializations, as hardened in
  lot 4-ter. Host native functions remain trusted code outside
  preemption, documented.
- `expand` states the real complexity and lazy/materializing character
  of each new primitive, including value-dependent cases; `check`
  knows the new names, arities, and declared capabilities; JSON
  diagnostics carry the same codes and spans as text diagnostics.
- Portability: Linux ARM64 under Termux/PRoot and native Android
  ARM64 (Bionic) are distinct qualifications; one does not imply the
  other. ARMv7 remains explicitly unqualified until measured.


## B6 — SHA-256

`sha256(text)` accepts exactly one string and returns the SHA-256
digest of its UTF-8 bytes as 64 lowercase hexadecimal characters.

- No Unicode normalization or other transformation is performed.
- The result is deterministic and identical across supported targets.
- The function is pure: it performs no I/O, requires no capability,
  and does not modify engine or host state.
- Algorithm: SHA-256, FIPS 180-4.
- Complexity: O(n) time and O(1) auxiliary memory, excluding the
  fixed-size output.
- Cooperative fuel and deadline checks occur during block processing.
- No external dependency.
- This primitive provides an unkeyed digest, not authentication,
  a digital signature, encryption, or tamper resistance against an
  actor able to rewrite the complete journal and recompute its hashes.

Official test vectors: NIST SHA-256 vectors for the empty message,
`abc`, the 448-bit message, the 896-bit message, and one million
`a` characters.
