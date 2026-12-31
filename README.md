![ZYQ — Write less. Run fast.](.assets/banner.svg)

# ZYQ

### Write less. Run fast.

[![CI](https://github.com/Ruraam/Zyq/actions/workflows/ci.yml/badge.svg)](https://github.com/Ruraam/Zyq/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/Ruraam/Zyq?display_name=tag)](https://github.com/Ruraam/Zyq/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/Ruraam/Zyq/v0.1.1/total)](https://github.com/Ruraam/Zyq/releases/tag/v0.1.1)
[![License](https://img.shields.io/github/license/Ruraam/Zyq)](LICENSE)
[![MSRV](https://img.shields.io/badge/MSRV-1.89.0-orange)](https://github.com/Ruraam/Zyq#platforms-and-qualification)
[![Rust](https://img.shields.io/badge/language-Rust-orange?logo=rust)](https://www.rust-lang.org/)
[![GitHub stars](https://img.shields.io/github/stars/Ruraam/Zyq?style=social)](https://github.com/Ruraam/Zyq/stargazers)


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

## Install a Zyq program

Install any `.zyq` script as a command in your PATH (one command):

```sh
zyq install mytool.zyq            # installs as `mytool`
zyq install mytool.zyq mytool     # explicit command name
zyq install mytool.zyq --allow fs.read,process.run,args
```

This copies the script to `/usr/local/share/zyq/apps/<name>.zyq` and generates an executable Zyq command in `/usr/local/bin/<name>`.

### Shebang (direct execution)

Add a shebang and (optionally) declare capabilities in the script header:

```zyq
#!/usr/bin/env zyq
# zyq: --allow args,fs.read

>"hello"
>args()
```

Then:

```sh
chmod +x mytool.zyq
./mytool.zyq foo bar
```

Capabilities declared with `# zyq: --allow ...` (also `--deny`, `--allow-all`, `--manifest`) are applied automatically when the script is run.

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

SHA-256 digests are built in — pure, deterministic, no capability needed:

```sh
zyq -e '>sha256("abc")'
# ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad
zyq --allow fs.read -e '>sha256_file("backup.bin")'
# streams the file in 8192-byte chunks, constant memory
```

### Atomic compare-and-replace

`atomic_replace_if_hash(path, expected, data)` publishes a complete file only when the target still matches the expected SHA-256 digest, or `absent` when it must not exist. It requires the separate `fs.atomic_write` capability and returns `written`, `conflict`, or `published_not_durable`. The CLI host locks a persistent sidecar file, checks the digest under the lock, writes and syncs a same-directory temporary, renames it over the target, then syncs the parent directory. The lock is advisory: it serializes cooperating writers, not external mutation. Errors before rename leave the target unchanged; `write` keeps its non-atomic semantics.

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

Install the latest stable Linux release (no Rust toolchain required):

```sh
curl -fsSL https://raw.githubusercontent.com/Ruraam/Zyq/main/install.sh | sh
```

By default, the installer places `zyq` in `$HOME/.local/bin` and adds that
directory to Bash, Zsh, or Fish startup configuration. Open a new terminal
after installation. For a system-wide installation:

```sh
curl -fsSL https://raw.githubusercontent.com/Ruraam/Zyq/main/install.sh -o install-zyq.sh
sudo PREFIX=/usr/local sh install-zyq.sh
rm install-zyq.sh
```

The installer detects Linux architecture and, on ARM64, GNU/glibc versus musl.
It downloads the matching binary from the latest GitHub release, verifies it
against the published `SHA256SUMS`, installs it, and runs a calculation smoke
test. Supported release targets are ARM64 GNU, ARM64 musl, and x86-64 musl.
Native Android/Bionic is not qualified.

### Build from source

A stable Rust toolchain is required (MSRV 1.89.0):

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

## Platforms and qualification

- **ARM64 Linux (GNU/glibc):** binary provided; 311/311 tests on native ARM64.
- **ARM64 Linux (musl):** static binary provided; 311/311 tests on native ARM64.
- **ARM64 Debian 13 PRoot:** distributed musl binary validated in 7/7 functional
  scenarios. This is a Linux userspace qualification, not native Android/Bionic.
- **ARM64 UML:** compilation validated; functional qualification is partial (5/7
  documented scenarios).
- **x86-64 Linux (musl):** static-PIE binary exercised under QEMU; 216 core/std
  tests passed. This is emulated, not a native x86-64 hardware qualification.

**Not qualified:** native Android/Bionic, ARMv7, Windows, and native x86-64
hardware. Testing on the i7-860 is pending.

MSRV: Rust 1.89.0 (edition 2021). Static musl links libc statically; it does not
remove libc. See the [Android/UML qualification report](docs/ZYQ-ANDROID-QUALIFICATION.md)
for the detailed scope and limitations.

## Status

**Latest release: [v0.1.1](https://github.com/Ruraam/Zyq/releases/tag/v0.1.1).**
v0.1.1 is a security and robustness release: capability headers declare
requirements instead of granting permissions, `zyq install` is hardened, and
22 audit fixes are included. The release contains three Linux binaries
(ARM64 GNU, ARM64 musl, and x86-64 musl) built and smoke-tested by GitHub
Actions on native runners; SHA-256 digests are in `SHA256SUMS` on the
[release page](https://github.com/Ruraam/Zyq/releases/tag/v0.1.1).

The implementation includes the core interpreter, lazy streams and capabilities,
dictionaries, `expand`/`check`, the REPL, shell-free `run`/`exit`, and a public
embeddable API with fuel, deadline, memory, and depth limits. The project has 368
automated tests, zero external dependencies, and no `unsafe` in the three crates.

Phase 2B provides 26 standard-library functions for JSON, strings, collections,
files/paths, mathematics, and the unkeyed SHA-256 digests (B6, including streaming `sha256_file`), specified in
[docs/specification-2b-en.md](docs/specification-2b-en.md). See the
[phase 2 roadmap](docs/phase-2-roadmap.md). Zyq makes no performance claim it has
not measured; benchmarks are not part of the v0.1 qualification.

## Documentation

- [Specification (English, normative)](docs/specification-en.md)
- [Spécification (français)](docs/specification-fr.md)
- [Architecture](docs/architecture.md)
- [Roadmap](docs/roadmap.md)
- [Test matrix](docs/test-matrix.md)

## License

MIT
