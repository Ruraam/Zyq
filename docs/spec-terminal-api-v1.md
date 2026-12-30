# Zyq terminal API — v1 design specification (v2.5)

**Status:** v2.5 session-scoped proposal for independent review (documentation only; not an implementation mandate)  
**Scope:** Zyq runtime and native CLI host only. Zyqtop is explicitly out of scope for this phase.  
**Revision base:** v2.4 on `spec/terminal-api-v1`; this v2.5 change specifies the proposed signal-notification and terminal-restoration architecture and is documentation-only.  
**Supersedes:** v1, v2, v2.1, v2.2, v2.3, and v2.4 drafts; resolves the inter-call canonical-mode gap by making raw input an explicit session-scoped lifecycle.

## 1. Goals

Provide the minimum host-mediated terminal primitives needed by interactive Zyq programs, without adding terminal-specific behavior to `zyq-core`'s interpreter and without weakening the capability model.

The API must support:

- detecting whether standard input and output are interactive terminals;
- obtaining terminal dimensions;
- writing terminal output without an implicit newline;
- waiting for a key for a bounded duration, returning on timeout;
- entering a non-canonical input session explicitly and restoring terminal state exactly when that session ends or the host unwinds.

A timed key wait is deliberately preferred over a separate `sleep`: the same operation drives both refresh cadence and keyboard input, avoiding a busy loop.

## 2. Non-goals

- No dashboard implementation and no changes to Zyqtop in this phase.
- No shelling out to `stty`, `tput`, or another process.
- No terminal handling in `zyq-core` beyond the abstract Host contract.
- No promise of identical behavior on non-TTY streams, Windows consoles, or unsupported terminals.
- No full-screen framework, mouse input, alternate screen management, paste protocol, or terminfo database in v1.
- No `ctrl_c` key token in v1; Ctrl-C remains POSIX signal behavior (see §6).
- No implementation, workflow change, CI run, merge, or release as part of this documentation revision.

## 3. Proposed language API

Expose five native functions from `zyq-std`:

### `terminal_info()`

Returns a dictionary with:

- `stdin_tty`: boolean;
- `stdout_tty`: boolean;
- `columns`: positive integer when output is a TTY and dimensions are known, otherwise `none`;
- `rows`: positive integer when output is a TTY and dimensions are known, otherwise `none`.

It does not change terminal state. A non-TTY is a normal result, not an exception. A caller (such as Zyqtop in a later phase) must require both TTY flags before entering interactive mode.

`terminal_info()` is capability-gated (`terminal`) because it exposes host interaction state.

### `terminal_write(text)`

Writes the supplied string to standard output exactly as supplied, with no added newline, and flushes before returning.

Contract:

- writes exactly `text` bytes/characters as provided by the Zyq string value;
- adds no newline;
- performs an explicit flush before returning success;
- works when stdout is not a TTY (plain output is allowed);
- does not add, transform, sanitize, or interpret ANSI/terminal control sequences.

It must not silently fall back to line-oriented `>` output.

Diagnostics:

- wrong argument type/count: `E_TYPE` / existing arity diagnostics as applicable;
- write or flush failure: `E_IO` (recoverable).

### `terminal_session_begin()`

Begins an interactive input session. It requires `stdin_tty == true`, saves the complete original termios state, and enters the v1 non-canonical/no-echo profile described in §6. A second begin while a session is active returns `E_IO` (recoverable) and must not overwrite the original saved state. If setup fails, the original state is restored before the error is returned.

The session remains active across any number of `terminal_read()` and `terminal_write()` calls. This is the normative resolution of the inter-call input gap: keystrokes typed between timed reads are received immediately by the next read and are not held by canonical line discipline. `terminal_session_begin()` is not idempotent; callers must pair one successful begin with exactly one end.

### `terminal_session_end()`

Ends the active interactive input session and restores the exact termios state saved by the matching successful `terminal_session_begin()`. Calling end without an active session returns `E_IO` (recoverable). The active-session state is cleared only after successful restoration; on restore failure, return `E_IO` and retain enough state for the host's final cleanup attempt. End is idempotent at the host-cleanup layer, but a second language-level call without an active session reports `E_IO`.

### `terminal_read(timeout_ms)`

Waits up to `timeout_ms` milliseconds for one logical key event from standard input. It requires an active session established by `terminal_session_begin()`; otherwise it returns `E_UNSUPPORTED` (recoverable) without changing terminal state. It does not enter or leave raw mode itself.

Timeout contract:

- `timeout_ms` must be a Zyq integer >= 0, representing milliseconds.
- `0` means non-blocking poll (return a key if one is already available, otherwise `none`).
- Maximum v1 value: `2_147_483_647` ms (`i32` max, chosen for POSIX `poll` compatibility).
- Negative value or value greater than `2_147_483_647`: `E_RANGE` (recoverable).
- Wrong type: `E_TYPE`.

Result contract:

- returns `none` on timeout/no available key;
- returns a string token for one logical key event;
- never hangs without bound;
- never allocates without bound while parsing an escape sequence.

v1 key vocabulary (closed):

- printable ASCII characters: a single-character string containing one byte/value in U+0020..U+007E;
- `enter`
- `tab`
- `backspace`
- `escape`
- `up`
- `down`
- `left`
- `right`
- `unknown`

Explicitly out of v1 vocabulary: `ctrl_c` (Ctrl-C is not promised as an API token; see §6), function keys, Home/End/Page keys, mouse events, paste events, IME composition, and non-ASCII characters.

Deterministic parsing rules:

- The reader operates on bytes read from stdin.
- A printable ASCII byte (`0x20..0x7E`) returns that single-character string.
- `0x0D` (`CR`) or `0x0A` (`LF`) returns `enter`.
- `0x09` returns `tab`.
- `0x7F` (DEL) or `0x08` (BS) returns `backspace`.
- `0x1B` starts escape-sequence parsing:
  - if `ESC` is followed by `[` and then `A`/`B`/`C`/`D`, return `up`/`down`/`right`/`left`;
  - if `ESC` is followed by `O` and then `A`/`B`/`C`/`D` (SS3 arrows), return `up`/`down`/`right`/`left`;
  - if `ESC` is received alone and the escape ambiguity delay expires with no further byte, return `escape`;
  - if an escape sequence is incomplete when the ambiguity delay expires, return `unknown` (except the ESC-alone case above);
  - if an escape sequence is unknown/unsupported in v1, consume at most the bounded sequence limit and return `unknown`.
- A non-ASCII leading byte (`>= 0x80`) or an invalid UTF-8/invalid control sequence byte outside the supported set is handled deterministically: consume a bounded amount (at most one UTF-8 lead sequence length when determinable, otherwise one byte) and return `unknown`. It must not panic.
- Any other unsupported control byte returns `unknown`.

Normative bounds:

- Maximum escape-sequence buffer: 16 bytes total for one pending sequence.
- Escape ambiguity delay: 50 ms maximum after `ESC` (or the remaining read deadline, whichever is smaller). This delay exists only to distinguish bare `ESC` from an escape sequence; it must not extend the call beyond `timeout_ms`.
- The implementation must not wait indefinitely for sequence completion.

### `terminal_available()` — omitted from v1

Do not add this function. Its result duplicates `terminal_info()` and risks ambiguous semantics (input TTY versus output TTY). Callers must inspect the two explicit flags.

## 4. Host boundary

The current architecture places all external I/O behind `zyq_core::host::Host`; `zyq-std` registers language functions and the CLI supplies the native implementation. Preserve that boundary (`crates/zyq-core/src/host.rs`, `crates/zyq-core/src/interp/mod.rs`, `crates/zyq-std/src/lib.rs`, `crates/zyq-cli/src/main.rs`).

Add narrowly scoped host operations corresponding to the five public functions (no `terminal_available`). Prefer typed Rust results over passing language dictionaries through the Host trait. A suggested shape is:

- `TerminalInfo { stdin_tty: bool, stdout_tty: bool, columns: Option<u16/u32>, rows: Option<u16/u32> }`;
- `terminal_info(&mut self) -> Result<TerminalInfo, Diagnostic>`;
- `terminal_write(&mut self, text: &str) -> Result<(), Diagnostic>`;
- `terminal_session_begin(&mut self) -> Result<(), Diagnostic>`;
- `terminal_session_end(&mut self) -> Result<(), Diagnostic>`;
- `terminal_read(&mut self, timeout_ms: u32/i32 as decided by implementation, within v1 range) -> Result<Option<String /* normalized key token */>, Diagnostic>`.

The exact Rust names are implementation details for T2; the behavioral contracts in this document are normative.

### Source compatibility (mandatory in v1)

Adding required methods to the public `Host` trait would break every external Host implementation. Therefore v1 must add terminal methods with **default implementations** (same compatibility pattern already used by `run_process_cancellable` in `crates/zyq-core/src/host.rs`).

Default-method contract:

- return a stable `E_UNSUPPORTED` diagnostic;
- message must identify the unsupported terminal operation;
- diagnostic is recoverable;
- no panic, no I/O side effect, no terminal mode mutation.

T2 must include a compile-time fixture proving that an external/minimal Host implementing only pre-terminal methods still compiles.

## 5. Capability and authorization

Add one capability named `terminal`, separate from `stdin`, `fs.read`, `fs.write`, `env`, `args`, and `process.run`.

The capability name `terminal` is unambiguous in the existing manifest/CLI grammar because capability names are parsed by `Capability::parse()` (`crates/zyq-core/src/host.rs`) and CLI/manifest parsing already delegates to it (`crates/zyq-cli/src/main.rs`).

Required integration checklist (complete):

- `zyq-core` capability enum: add `Terminal` variant, include it in `Capability::ALL`, `name() -> "terminal"`, `parse("terminal")`.
- `zyq-core` runtime: add engine host wrappers for terminal operations that call `require_capability(Capability::Terminal, span)` before any Host access; keep terminal methods separate from stdin/file/process/env/args wrappers.
- `zyq-std`: map `terminal_info`, `terminal_write`, `terminal_session_begin`, `terminal_session_end`, and `terminal_read` to `Capability::Terminal` in `capability_for()`; register all five natives in `install()`; natives must pass through engine wrappers / capability checks before host I/O.
- static analysis/check: `zyq check` must report missing `terminal` capability for direct references/calls to terminal natives when capabilities are restricted.
- CLI: `--allow terminal` and `--deny terminal` accepted through existing capability parsing; `--allow-all` includes terminal via `Capability::ALL`; `--deny` remains absolute priority; manifest may require `terminal` but cannot grant it.
- script/install metadata: terminal capability names in script headers/manifests follow existing parsing rules.
- reporting/docs: capability usage/reporting surfaces include `terminal`; user docs/examples updated in T2 implementation phase.

Rules:

1. `terminal` is denied by default.
2. A script manifest may declare that it needs `terminal`, but cannot grant it.
3. Only the trusted host invocation can grant it, consistent with the existing capability model.
4. Every terminal native checks the capability before performing any host I/O or terminal-mode mutation.
5. `terminal_info()` is also gated.
6. Granting `stdin` alone does not grant raw key access; granting `terminal` does not grant filesystem, env, args, process, or stdin-stream access.

## 6. Native Linux CLI behavior, termios profile, and signals

The first implementation target is Linux (including supported Linux environments where Zyq runs). The host must:

- detect stdin and stdout TTY independently;
- obtain dimensions using the platform terminal interface, returning `none` when unavailable;
- write and flush bytes to stdout without line transformation;
- use a bounded wait primitive for key input;
- save and restore the exact prior terminal settings for a complete session;
- keep non-canonical mode active across timed reads so inter-call keystrokes are not line-buffered;
- avoid changing terminal settings when the required input TTY is absent or the session cannot safely begin.

Do not invoke external commands to implement these operations.

### Termios profile (normative for `terminal_session_begin` / `terminal_session_end`)

Only `terminal_session_begin()` changes terminal mode. It saves the full original termios state and applies the profile below. The profile remains active across `terminal_read()` calls, including the intervals between calls, until `terminal_session_end()` or host-level emergency cleanup restores the exact saved state. `terminal_read()` must never toggle termios.

The following fields are modified as specified:

- `c_iflag`: clear `BRKINT`, `ICRNL`, `INLCR`, `IGNCR`, `IXON`, `IXOFF`, `ISTRIP`; preserve all other input flags unchanged. Clearing `ISTRIP` is normative: if the saved configuration had it set, high bits of received bytes would be stripped, breaking the deterministic non-ASCII / invalid-UTF-8 contract of §3. The exact saved state, `ISTRIP` included, is restored on session end or host-level emergency cleanup.
- `c_oflag`: no change (preserve output processing exactly as saved; in particular do not disable `OPOST`).
- `c_cflag`: no change to mode/character-size/parity/baud bits except bits required by the platform to keep the existing configuration valid; preserve saved values.
- `c_lflag`: clear `ICANON`, `ECHO`, `ECHOE`, `ECHOK`, `ECHONL`, `IEXTEN`; keep `ISIG` **enabled**; preserve all other local flags unchanged.
- `VMIN`: `0`.
- `VTIME`: `0` for all session reads. `terminal_read(timeout_ms)` must use `poll()` (or an equivalent readiness primitive) against a monotonic deadline; `VTIME` must not act as a second timeout source. The overall deadline is `timeout_ms`, including escape-sequence ambiguity handling; no wait step may overshoot it beyond scheduler tolerance.

No other termios behavior may be changed without an explicit specification update and justification.

Rationale/constraint:

- Canonical mode and echo are disabled so one key can be read without Enter and without local echo.
- `ISIG` remains enabled in v1, so Ctrl-C keeps its POSIX signal semantics. The v1 API therefore does **not** promise a `ctrl_c` key token.
- Output processing is preserved to avoid unexpected side effects on stdout rendering.

### Signal and interruption contract

#### Architecture: signal notification, normal-context cleanup

T2 must use a two-stage design. A POSIX signal handler is only a notification path; it must not run interpreter code, acquire Rust locks, allocate, format diagnostics, unwind, or call arbitrary Rust functions.

- Create a private, nonblocking, close-on-exec self-pipe owned by the Linux CLI terminal coordinator. The read end is included in the same `poll()` set as stdin; the write end is used only to wake the coordinator.
- Install `sigaction()` handlers for `SIGINT`, `SIGTERM`, `SIGHUP`, `SIGQUIT`, `SIGTSTP`, `SIGTTIN`, and `SIGTTOU` only while a terminal session is active. Save the previous dispositions and restore them when the coordinator is dismantled.
- A handler performs only an async-signal-safe `write()` of a compact signal identifier to the self-pipe, then returns. It must preserve and restore `errno`. It must not call `tcsetattr()`, Rust APIs, logging, allocation, locks, or the Zyq engine.
- The pipe is nonblocking. If a write reports `EAGAIN`, an unread wakeup is already pending; the coordinator must drain the pipe and process the recorded pending signal state. T2 must use a signal-safe pending representation and prove that a full pipe cannot lose the fact that an interruption is pending. Signals may coalesce; the first pending termination signal takes precedence over later ones, while stop signals are processed one at a time.
- Do not use `SA_RESTART` for these handlers. Interrupted blocking operations must return to the coordinator. The only permitted blocking wait in the key-read path is the bounded `poll()` over stdin and the self-pipe.
- The coordinator processes notifications in ordinary thread context. It restores terminal state before propagating a termination or performing a job-control stop. Runtime safe points must also observe pending termination when the interpreter is executing code rather than waiting in `poll()`; a signal must not be deferred indefinitely by a CPU-bound script.
- T2 must specify and test the signal-safe pending representation, pipe-full behavior, signal coalescing/priority, and the ownership/lifetime rules that prevent a handler from writing to a closed or reused descriptor.

This design deliberately keeps terminal restoration out of the asynchronous handler. Although selected POSIX functions have async-signal-safe status, calling terminal and Rust runtime operations directly from a handler would create unnecessary state and reentrancy hazards.

#### Termination signals

For `SIGINT`, `SIGTERM`, `SIGHUP`, and `SIGQUIT`:

1. The handler notifies the coordinator and returns.
2. The coordinator stops further Zyq execution and attempts exact termios restoration in normal context. Restoration is idempotent and uses the original saved state.
3. The coordinator restores the previous disposition for the received signal, closes/unregisters its self-pipe only after handlers can no longer target it, and re-delivers the signal to the process so the previous/default process semantics are preserved.
4. If restoration fails, the process still follows the signal's normal termination semantics; the host must emit or retain the deterministic `E_IO` restoration diagnostic where the execution model permits it, but must not suppress the signal merely to preserve a diagnostic.

Signals arriving during setup or teardown must be serialized with session-state transitions. T2 must block the managed signal set around publication/removal of the active coordinator and its descriptors, then restore the caller's prior signal mask. The implementation must not expose a window in which a handler can write to a closed or recycled descriptor.

#### Job-control suspension and resume

For `SIGTSTP`, `SIGTTIN`, and `SIGTTOU`:

1. The handler only notifies the coordinator.
2. In normal context, the coordinator restores the exact saved termios state before stopping.
3. It temporarily restores the default disposition for the stop signal, unblocks that signal, and re-delivers it to the process. This lets the shell/job-control environment perform the actual stop.
4. After the process resumes (normally due to `SIGCONT`), execution continues after the re-delivery point. The coordinator reinstalls its session handlers, re-enters the specified noncanonical/no-echo profile, and resumes the active session. If reapplication fails, the session is marked unusable, a deterministic `E_IO` is returned, and final cleanup still attempts restoration.
5. The coordinator must handle a termination signal pending during the stop/resume transition before accepting further key input.

The self-pipe and handler lifetime must remain valid across the stop/resume sequence. Keys typed while the process is stopped belong to the foreground shell or another foreground process; they are not promised to be delivered to the suspended Zyq session.

#### Session cleanup and runtime exits

- Save termios once before entering session mode; keep the saved structure immutable until restoration succeeds and the session is fully dismantled.
- Restore exact saved termios on explicit `terminal_session_end()`, every ordinary interpreter/runtime exit that abandons an active session, and host shutdown/cleanup.
- A timeout or key result from `terminal_read()` does not restore termios. Invalid read arguments and recoverable read errors do not silently end the session.
- Fuel exhaustion, deadline expiry, explicit exit, runtime error, and panic/unwind must all converge on the same host finalization path. A Rust `Drop` guard may provide unwind protection but is not the cleanup architecture and is not sufficient for signal termination.
- Interactive CLI execution must not be silently killed by a default fuel budget without cleanup. T2 must define how interactive programs raise or disable fuel and ensure all engine stop paths reach host finalization.
- Restore failure must remain observable as `E_IO`; it must not be masked by the primary error. If both the primary operation and restoration fail, report restoration failure and preserve the primary failure as context.
- Restoration is idempotent. `SIGKILL`, hardware crash, power loss, and abrupt host termination remain outside in-process guarantees.

#### Ownership constraints

- The CLI terminal coordinator is the sole owner of the saved termios state, self-pipe, installed signal dispositions, and session-active state.
- The coordinator must run all state transitions and cleanup on the owning runtime thread. The handler must not access mutable Rust session state.
- T2 must either guarantee that the CLI process has no additional threads while the terminal session is active, or provide a separately reviewed process-wide signal-mask/descriptor-lifetime design. A thread-local mask change must not be presented as process-wide signal serialization.
- The coordinator must preserve and restore prior signal dispositions and the prior signal mask. It must not silently replace application-installed handlers permanently.

### Non-TTY behavior

- `terminal_info()` returns false TTY flags and unknown dimensions.
- `terminal_write()` may write ordinary output to non-TTY stdout; it must never emit cursor-control sequences automatically.
- `terminal_session_begin()` on non-TTY stdin returns `E_UNSUPPORTED` (recoverable), explaining that an interactive session requires a TTY, and must not mutate termios. `terminal_read()` without an active session also returns `E_UNSUPPORTED`. These codes are normative, not implementation-chosen.

## 7. Error and lifecycle contract

Diagnostics (normative):

- `E_UNSUPPORTED` (recoverable): Host does not support the requested terminal operation (including default Host methods).
- `E_RANGE` (recoverable): `timeout_ms` is negative or greater than `2_147_483_647`.
- `E_TYPE`: wrong argument type/count for terminal natives.
- `E_IO` (recoverable): read/write/flush/termios query/mode-change/restore failure, duplicate session begin, or session end without an active session.
- Capability denial uses the normal capability diagnostic path (`E_CAPABILITY`), as with existing gated operations.

Behavioral rules:

- Timeouts are values (`none`), not errors.
- No completed Zyq program invocation may leave the terminal in a modified mode. An active session must be restored by explicit `terminal_session_end()` or by mandatory host-level cleanup on every interpreter/runtime termination path.
- Restore failure must never be silently discarded.
- If `terminal_session_end()` cannot restore termios, it returns `E_IO`; the host retains the saved state and must make a final cleanup attempt before process termination.
- If session setup or another operation fails and cleanup also fails, return one deterministic `E_IO` diagnostic that reports restoration failure and includes the original failure as context. Restoration failure must not be masked.
- A `terminal_read()` timeout, key result, or recoverable read error does not end the session and therefore does not trigger restoration.
- Default Host methods must return explicit `E_UNSUPPORTED` diagnostics and must never panic.

## 8. Dependency decision (resolved for T2)

**Decision: authorize the `libc` crate as the minimal POSIX binding dependency, scoped exclusively to the Linux implementation in `zyq-cli`.**

Normative dependency boundaries:

- Add `libc` only as a target-specific dependency of `crates/zyq-cli` for `target_os = "linux"`; do not add it to workspace-wide dependencies.
- `zyq-core` and `zyq-std` remain free of `libc` and all OS-specific dependencies. Their terminal surface remains the abstract Host contract and native registration/capability layer.
- Keep all `libc` usage inside a private CLI implementation module (for example, `crates/zyq-cli/src/terminal/linux.rs`). Do not expose `libc` types or constants through public Zyq APIs or the public `Host` trait.
- Use `libc` for the required POSIX interfaces: termios save/apply/restore, `poll`, terminal-size `ioctl`, and signal primitives as justified by the reviewed T2 design. Use Rust `std::time::Instant` for monotonic deadlines unless T2 demonstrates a concrete need for a lower-level clock binding.
- Do not hand-write `extern "C"` declarations, duplicate platform ABI structs/constants, or use unchecked assumptions about termios layouts. Use the crate's target-specific bindings.
- Do not add a terminal framework (`crossterm`, `termion`, `nix`, or equivalent) for this v1 scope. A future requirement that materially exceeds this narrow API needs a separate decision.
- Non-Linux targets must retain the Host default `E_UNSUPPORTED` behavior unless separately specified and reviewed. This authorization does not implicitly extend to Android or other non-`target_os = "linux"` targets.
- This is dependency authorization only. It does not authorize implementation, a Cargo manifest edit, a lockfile change, signal-handler implementation, CI, merge, or release.

Rationale: Rust `std` does not expose the complete POSIX termios/poll/ioctl/signal surface required by this contract. The `libc` crate supplies low-level bindings without imposing a terminal abstraction or moving OS-specific concerns into the core crates.

## 9. Required tests before implementation is accepted (T2 acceptance matrix)

### Compile/compatibility

- Minimal/pre-existing external Host implementation (no terminal methods) compiles against Zyq core because terminal Host methods have defaults.
- Default terminal methods return `E_UNSUPPORTED` (recoverable) and do not panic.

### Capability / static analysis / CLI policy

- `terminal_info`, `terminal_write`, `terminal_session_begin`, `terminal_session_end`, and `terminal_read` are rejected without `terminal` capability.
- Each function is available when `terminal` is granted.
- A manifest requiring `terminal` cannot self-grant it.
- `--allow terminal` grants it; `--deny terminal` denies it; `--deny` wins over `--allow` and `--allow-all`.
- `--allow-all` includes `terminal` unless denied/manifest-restricted by policy.
- `zyq check` reports missing `terminal` capability for direct references/calls to terminal natives.
- No terminal host operation is invoked before runtime capability check (mock host counters/panics).

### Argument/diagnostic behavior

- Wrong arg type/count => `E_TYPE` (or existing arity diagnostic where applicable).
- `timeout_ms < 0` => `E_RANGE`.
- `timeout_ms > 2_147_483_647` => `E_RANGE`.
- `timeout_ms == 0` polls and may return `none`.
- `timeout_ms == 2_147_483_647` is accepted by validation (behavior remains bounded by host call).
- Unsupported host => `E_UNSUPPORTED`.
- Read/write/flush/termios/restore failures => `E_IO`; restore failure is never masked.

### Linux PTY integration tests

Use a pseudo-terminal (PTY), not a developer's interactive terminal:

- `terminal_info()` reports stdin/stdout TTY flags and dimensions correctly; dimensions independent of redirection cases.
- `terminal_read()` returns a key without requiring Enter.
- `timeout_ms == 0` returns quickly with `none` when no key is available.
- timeout returns within bounded tolerance and does not spin.
- printable ASCII, `enter`, `tab`, `backspace` are normalized.
- arrow keys (`ESC [ A/B/C/D` and `ESC O A/B/C/D`) are normalized.
- bare `ESC` returns `escape` after ambiguity delay.
- unknown/incomplete escape sequences return `unknown` deterministically (bounded).
- non-ASCII bytes and invalid UTF-8 return `unknown` deterministically with bounded consumption.
- `terminal_write()` output bytes are exact, flushed, and no newline is added.
- `terminal_write()` works on non-TTY stdout and emits no automatic ANSI sequences.
- original termios remains in the session profile across key reads, timeouts, and inter-call gaps; it is restored after explicit session end, write/read failure followed by cleanup, and interpreter/runtime failure.
- `SIGINT`, `SIGTERM`, `SIGHUP`, and `SIGQUIT` during a blocking/pending read do not leave the PTY in raw/non-canonical mode.
- `SIGTSTP` during a session restores the saved termios before stopping; `SIGCONT` reapplies the session profile and reads continue (or the documented-limitation path above is asserted instead).
- redirected stdin/stdout never causes raw mode to be enabled.
- `terminal_session_begin()` enters the specified profile once; repeated reads do not reapply or restore termios.
- inject `q`, printable keys, and arrow sequences strictly between two `terminal_read()` calls; the next read returns them in order without requiring Enter.
- periodic refresh loop: at least 20 PTY cycles of `terminal_read(interval_ms)` with occasional key injection during both pending reads and inter-call gaps; no hang, no lost input, no busy loop, and no deadline drift beyond tolerance.
- `terminal_session_end()` restores the byte-for-byte original termios state.
- interpreter success, runtime error, explicit exit, and signal interruption each trigger restoration through the documented cleanup path.
- begin failure, duplicate begin, end without begin, and restore failure have deterministic diagnostics and preserve the original saved state for a final cleanup attempt.

`SIGKILL` must not be tested as a successful restoration scenario; it is documented as outside in-process guarantee.

## 10. Zyqtop integration contract (later phase)

Only after the Zyq API is implemented and qualified:

- interactive mode requires both `stdin_tty` and `stdout_tty`;
- otherwise Zyqtop emits a clear diagnostic or selects its documented non-interactive behavior; it must not hang;
- Zyqtop calls `terminal_session_begin()` once before the interactive loop, uses `terminal_read(interval_ms)` as the timed event wait (not a busy loop), and calls `terminal_session_end()` on normal `q` exit;
- the runtime/CLI host guarantees emergency restoration if Zyqtop exits through an interpreter/runtime error or a handled termination signal;
- Ctrl-C follows POSIX signal behavior in v1 (no `ctrl_c` token contract);
- CPU utilization is calculated from deltas between consecutive `/proc/stat` samples, with the first sample treated as a baseline;
- `--plain` remains a separate, stable snapshot path with no terminal capability requirement;
- process disappearance and unreadable `/proc` entries retain the current tolerant behavior.

## 11. Open decisions for T2

These decisions remain open (and block implementation start):

1. **Signal coordinator implementation details:** exact signal-safe pending representation, self-pipe full/coalescing policy, descriptor lifetime proof, and serialization of setup/teardown with signal delivery.
2. **Job-control feasibility:** prove the restore-stop-resume-reapply sequence for SIGTSTP/SIGTTIN/SIGTTOU on the supported Linux PTY environments, or explicitly narrow the v1 guarantee and tests.
3. **Session ownership and host finalization:** exact Host state representation and how the CLI host guarantees cleanup on every interpreter exit path, including early return and panic/unwind; establish the single-thread constraint or a reviewed process-wide alternative.
4. **Exact Host method Rust signatures:** concrete type names, timeout integer Rust type (`u32`/`i32`), and token representation.
5. **Restore-failure diagnostic payload:** final message/context format when restore fails after primary success/failure (code remains `E_IO`).

**Acceptance gate:** no Zyqtop refresh-loop work and no T2 implementation merge start until the Host compatibility test, capability/static/CLI tests, PTY restoration tests, and signal-interruption tests pass per §9.
