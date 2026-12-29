# Zyq terminal API — v1 design specification

**Status:** proposal for review; not an implementation mandate  
**Scope:** Zyq runtime and native CLI host only. Zyqtop is explicitly out of scope for this phase.  
**Baseline:** `main` at `5ce0a2bb685dedafed2eee3f291d9fac5690042a` (2026-12-29).

## 1. Goals

Provide the minimum host-mediated terminal primitives needed by interactive Zyq programs, without adding terminal-specific behavior to `zyq-core`'s interpreter and without weakening the capability model.

The API must support:

- detecting whether standard input and output are interactive terminals;
- obtaining terminal dimensions;
- writing terminal control sequences without an implicit newline;
- waiting for a key for a bounded duration, returning on timeout;
- restoring terminal state on every ordinary success and error path.

A timed key wait is deliberately preferred over a separate `sleep`: the same operation drives both refresh cadence and keyboard input, avoiding a busy loop.

## 2. Non-goals

- No dashboard implementation and no changes to Zyqtop in this phase.
- No shelling out to `stty`, `tput`, or another process.
- No terminal handling in `zyq-core` beyond the abstract Host contract.
- No promise of identical behavior on non-TTY streams, Windows consoles, or unsupported terminals.
- No full-screen framework, mouse input, alternate screen management, or terminfo database in v1.
- No claim that this proposal is source-compatible until the public Host trait and downstream embedders have been checked.

## 3. Proposed language API

Expose four native functions from `zyq-std`:

### `terminal_info()`

Returns a dictionary with:

- `stdin_tty`: boolean;
- `stdout_tty`: boolean;
- `columns`: positive integer when output is a TTY and dimensions are known, otherwise `none`;
- `rows`: positive integer when output is a TTY and dimensions are known, otherwise `none`.

It does not change terminal state. A non-TTY is a normal result, not an exception. Zyqtop must require both TTY flags before entering interactive mode.

### `terminal_write(text)`

Writes the supplied string to standard output exactly as supplied, with no added newline, and flushes before returning. It is intended for ordinary text and terminal control sequences (for example ANSI cursor movement and screen clearing). It does not interpret or sanitize escape sequences.

The call fails with a recoverable I/O diagnostic on write/flush failure. It must not silently fall back to line-oriented `>` output.

### `terminal_read(timeout_ms)`

Waits up to the supplied non-negative integer number of milliseconds for one logical key event.

- Returns `none` on timeout.
- Returns a string token for a key event.
- v1 tokens: printable ASCII characters, `enter`, `tab`, `backspace`, `escape`, `up`, `down`, `left`, `right`, and `ctrl_c` only if the host elects to report it as input rather than delivering a signal.
- Arrow-key escape sequences must be parsed with bounded buffering and a bounded escape-sequence timeout; arbitrary input must not cause unbounded waiting or allocation.
- A zero timeout is a non-blocking poll.
- Negative values and values outside the host's supported timeout range produce a range diagnostic.

For v1, non-ASCII key composition and paste protocols are out of scope. Unknown or incomplete escape sequences must produce a bounded `escape`/unknown-key result rather than hang.

**Terminal mode lifetime:** the CLI host must scope raw/non-canonical input mode to the duration of this call and restore the previous settings before returning, including timeout and error returns. This avoids a persistent public `terminal_enter()/terminal_leave()` pair whose cleanup could be skipped by an early return. The host must also define and test behavior for SIGINT, SIGTERM, SIGHUP, and SIGQUIT while a read is pending; normal Rust drop guards alone do not guarantee cleanup when a process is terminated by a signal.

### `terminal_available()` — omit from v1

Do not add this function. Its result duplicates `terminal_info()` and risks ambiguous semantics (input TTY versus output TTY). Callers should inspect the two explicit flags.

## 4. Host boundary

The current architecture places all external I/O behind `zyq_core::host::Host`; `zyq-std` registers language functions and the CLI supplies the native implementation. Preserve that boundary.

Add narrowly scoped host operations corresponding to the four public functions. Prefer typed Rust results over passing language dictionaries through the Host trait. A suggested shape is:

- `TerminalInfo`: input/output TTY flags and optional dimensions;
- `terminal_info()`: returns `TerminalInfo`;
- `terminal_write(text)`: returns success/failure;
- `terminal_read(timeout)`: returns an optional normalized key token.

**Compatibility requirement:** adding required methods to the public `Host` trait would break every external Host implementation. New methods should therefore have default implementations that return a stable unsupported-operation diagnostic, unless a deliberate major-version break is approved. Add a compile-time/test fixture representing a minimal pre-existing Host implementation to prove compatibility.

The exact public Rust type names and diagnostic code are implementation details to settle during T2, not reasons to weaken these behavioral contracts.

## 5. Capability and authorization

Add one capability named `terminal`, separate from `stdin`, `fs.read`, and `process.run`.

Required integration points:

- `Capability` enum, `ALL`, `name()`, and `parse()` in `zyq-core`;
- manifest parsing/validation and CLI `--allow terminal` handling;
- `zyq-std::capability_for()` for all four exposed native names;
- static-analysis and runtime-denial tests;
- user-facing capability documentation and examples.

Rules:

1. `terminal` is denied by default.
2. A script manifest may declare that it needs `terminal`, but cannot grant it.
3. Only the trusted host invocation can grant it, consistent with the existing capability model.
4. Every terminal native checks the capability before performing host I/O.
5. `terminal_info()` is also gated. This avoids an unapproved program probing host interaction state.
6. Granting `stdin` alone does not grant raw key access; granting `terminal` does not grant filesystem or process access.

## 6. Native Linux CLI behavior

The first implementation target is Linux, including the supported Linux environments in which Zyq is run. The host must:

- detect stdin and stdout TTY independently;
- obtain dimensions using the platform terminal interface, returning `none` when unavailable;
- write and flush bytes to stdout without line transformation;
- use a bounded wait primitive for key input;
- save and restore the exact prior terminal settings;
- preserve signal and terminal state correctly on interruption;
- avoid changing terminal settings when either the required input TTY is absent or the call cannot safely proceed.

Do not invoke external commands to implement these operations.

The repository architecture currently states that v1 uses the Rust standard library only. Rust's standard library does not expose the complete POSIX termios/poll/ioctl surface required here. T2 must therefore make an explicit dependency decision before implementation (for example, a narrowly scoped `libc` dependency, with target and safety review), or present an alternative that meets the same requirements without shelling out. This specification does not silently authorize adding a dependency.

Non-TTY behavior:

- `terminal_info()` returns false TTY flags and unknown dimensions.
- `terminal_write()` may write ordinary output only if the host contract explicitly permits non-TTY output; it must never emit cursor-control sequences automatically.
- `terminal_read()` returns a stable recoverable diagnostic explaining that interactive input requires a TTY.

## 7. Error and lifecycle contract

- Timeouts are values (`none`), not errors.
- Unsupported host implementations return a stable recoverable diagnostic.
- Permission denial uses the normal capability diagnostic path.
- Invalid arguments use existing type/range diagnostics.
- Read, write, flush, terminal-query, and restore failures are surfaced; restore failure must not be silently discarded.
- No native function may leave the terminal in a modified mode after an ordinary return, timeout, recoverable error, or interpreter error.
- Signal termination behavior must be explicitly tested and documented; it is a release blocker for interactive mode.

## 8. Required tests before implementation is accepted

### Standard-library and engine tests

- Each function is rejected without `terminal` capability.
- Each function is available when `terminal` is granted.
- A manifest requirement cannot self-grant the capability.
- Invalid argument types, negative timeout, and large timeout are handled deterministically.
- An old/minimal Host implementation still compiles due to default methods.
- Mock host tests cover TTY/non-TTY, dimensions unavailable, timeout, key event, read error, write error, and restore error.
- No terminal operation is invoked before the capability check.

### Linux integration tests

Use a pseudo-terminal (PTY), not the developer's interactive terminal:

- dimensions are reported correctly and independently of stdin/stdout redirection;
- key input is returned without requiring Enter;
- timeout returns within a bounded tolerance and does not spin;
- arrow sequences are bounded and normalized;
- output bytes are exact and flushed;
- original termios flags are restored after key, timeout, read error, and interpreter failure;
- SIGINT, SIGTERM, SIGHUP, and SIGQUIT do not leave the PTY in raw/non-canonical mode;
- redirected stdin/stdout never causes raw mode to be enabled.

## 9. Zyqtop integration contract (later phase)

Only after the Zyq API is implemented and qualified:

- interactive mode requires both `stdin_tty` and `stdout_tty`;
- otherwise Zyqtop emits a clear diagnostic or selects its documented non-interactive behavior; it must not hang;
- refresh uses `terminal_read(interval_ms)` as the timed event wait, not a busy loop;
- `q` exits and restores the terminal;
- CPU utilization is calculated from deltas between consecutive `/proc/stat` samples, with the first sample treated as a baseline;
- `--plain` remains a separate, stable snapshot path with no terminal capability requirement;
- process disappearance and unreadable `/proc` entries retain the current tolerant behavior.

## 10. Open decisions for T2

These decisions must be resolved before code changes:

1. Confirm the exact normalized key-token vocabulary and whether Ctrl-C is delivered as a signal or a key token.
2. Select and justify the Linux terminal dependency/API while respecting the current standard-library-only policy.
3. Define signal restoration strategy and test feasibility on all supported Linux targets.
4. Decide whether non-TTY `terminal_write()` is allowed for plain text (recommended: yes, with no implicit ANSI behavior).
5. Confirm whether capability name `terminal` is accepted in the existing manifest grammar without ambiguity.

**Acceptance gate:** no Zyqtop refresh-loop work starts until the Host compatibility test, capability tests, PTY restoration tests, and signal-interruption tests pass.
