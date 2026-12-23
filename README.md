![ZYQ — Write less. Run fast.](.assets/banner.svg)

# ZYQ

### Write less. Run fast.

ZYQ (pronounced "Zik") is an ultra-concise interpreted language for computation, data processing, and Unix automation. It combines vector operations, lazy streams, and a strict deterministic semantics in a single small binary — no Python, Bash, Node.js, JVM, or LLVM required.

```sh
zyq -e '+/(1..100)^2'
# 338350
```

## Why ZYQ?

- **Semantic compression.** Every short construct must remove syntactic noise or expose a whole operation to the engine. If it does neither, it does not belong in the language.
- **Vector-first.** Ranges, lists, maps, filters, and reductions are core language operations, not library afterthoughts.
- **Lazy by design.** Ranges and streams are processed without materializing them. ZYQ has processed 3 million lines under a 192 MiB memory limit.
- **Strict and predictable.** Dynamic but strict typing, checked integer overflow, exact integer/float comparisons, and structured diagnostics with precise source spans.
- **Unix-native.** `stdin` is a lazy line stream, diagnostics go to stderr, exit codes are documented, broken pipes exit cleanly, and scripts can run through a shebang.
- **Capability-based.** File, environment, argument, stdin, and process access is denied by default and granted explicitly (`--allow`, `--allow-all`); `--deny` always wins, and a declarative manifest can only restrict. A script can never grant itself permissions.
- **Small and self-contained.** Written in stable Rust, zero external crates, no `unsafe`, roughly 1.3 MB on ARM64.
- **Honest tooling.** `zyq expand` shows the desugared program and execution plan; `zyq check` performs static analysis. Neither executes your code, and neither claims a complexity it cannot prove.

ZYQ is not a jq clone, a shell replacement, or a Python competitor. It is a compact general-purpose language for the space between one-liners and full programs: calculations, pipelines, data shaping, and automation that should take one process and a few characters — not a framework.

## Quick examples

Sum of squares, as a lazy range and a reduction:

```sh
zyq -e '+/(1..100)^2'
# 338350
```

Filter, then map. `_` is the implicit argument; every `_` in the same group is the same value:

```sh
zyq -e '1..20|?(_%2==0)|(_^2)'
# [4, 16, 36, 64, 100, 144, 196, 256, 324, 400]
```

Placeholders compose without ceremony:

```sh
zyq -e '1..5|(_*_)'
# [1, 4, 9, 16, 25]
```

Count matching lines in a stream, without loading it:

```sh
zyq -e '>count(lines("app.log")|?contains(_,"ERROR"))'
```

One process, no `grep`: the file is read progressively, filtered lazily, and counted without ever materializing it. And `stdin` is a lazy line stream too, so ZYQ drops straight into Unix pipelines:

```sh
tail -f app.log | zyq -e '>count(stdin|?contains(_,"ERROR"))'
```

Dictionaries keep insertion order; `get` takes a default instead of raising:

```sh
zyq -e 'd={"a":1}; >get(d,"z",10)'
# 10
```

JSON is native — parse, shape, and write back in one process:

```sh
zyq -e 'd=from_json(read("data.json")); >to_json(d["items"]|?(_["price"]>10)|(_["name"]))'
# ["b"]
```

Strings are Unicode-correct by code point, never by byte:

```sh
zyq -e '>find("héllo","l")'   # 2
zyq -e '>repeat("ab",3)'      # ababab
```

Group data in one expression:

```sh
zyq -e '>group_by(["ant","bee","ape"],(_[0]))'
# {"a": ["ant", "ape"], "b": ["bee"]}
```

Functions are values; pipes apply them element by element:

```sh
zyq -e 'f(x)=x^2+1; >1..5|f'
# [2, 5, 10, 17, 26]
```

Run external processes without a shell — no word splitting, no metacharacter interpretation:

```sh
zyq -e 'r=run(["printf","%s","hello"]); >r["out"]'
# hello
```

And when you want to know what a program will actually do before running it:

```sh
zyq expand program.zyq   # desugared form + execution plan, nothing executed
zyq check program.zyq    # static syntax, scope, and capability analysis
zyq --repl               # interactive session, last result in `ans`
```

## Installation

ZYQ is pre-release. The first public release (v0.1) is coming soon.

To build from source today, with a stable Rust toolchain:

```sh
git clone https://github.com/Ruraam/Zyq
cd Zyq
cargo build --release
./target/release/zyq -e '2+3*4'
# 14
```

## Features

- Scalars, strings, lists, dictionaries, ranges, lazy sequences, and one-shot streams
- Vector arithmetic with scalar broadcasting; structural equality; element-wise `eq`
- Pipes for map (`a|f`) and filter (`a|?p`), prefix reductions (`+/a`, `*/a`), `fold`
- Placeholders `_`, `_1`, `_2` for terse anonymous functions
- Closures by reference, recursion, constants, block scoping
- Recoverable operational errors with lazy fallback: `count(lines("app.log")) ?? 0`
- Capability policy (`--allow`/`--deny`/`--allow-all`) for `fs.read`, `fs.write`, `env`, `args`, `stdin`, and `process.run`; manifests restrict only
- Structured diagnostics in text or JSON (`--json`), always on stderr
- `expand` and `check` tooling, an interactive REPL, shebang scripts
- Embeddable architecture: `zyq-core` (no implicit I/O), `zyq-std`, `zyq-cli`

## Platforms

MSRV: Rust 1.85.1 (edition 2021). Qualified: Linux ARM64 (Termux/PRoot-style
userspace, and native static-musl), Linux x86-64 under QEMU emulation.
Not qualified: Bionic-native Android, ARMv7, Windows (not announced).
Static musl links libc statically; it does not remove libc.

## Status

Phase 1 is complete. Lots 1–4 are implemented and merged: the core interpreter, lazy streams and capabilities, dictionaries, `expand`/`check`, the REPL, shell-free `run`/`exit`, and a public embeddable API with hardened fuel, deadline, memory, and depth limits — covered by 299 automated tests, audited independently, with zero external dependencies and no `unsafe`.

Phase 2B is complete: all 24 standard-library functions (JSON, strings, collections, files/paths, mathematics) are implemented and merged, specified in [docs/specification-2b-en.md](docs/specification-2b-en.md), roadmap in [docs/phase-2-roadmap.md](docs/phase-2-roadmap.md). A consolidation lot (capabilities, parser robustness, resources, CLI/process, portability/MSRV, maintenance) is required before the first public v0.1 release. Benchmarks come after correctness: ZYQ makes no performance claim it has not measured.

## Documentation

- [Specification (English, normative)](docs/specification-en.md)
- [Spécification (français)](docs/specification-fr.md)
- [Architecture](docs/architecture.md)
- [Roadmap](docs/roadmap.md)
- [Test matrix](docs/test-matrix.md)

## License

MIT
