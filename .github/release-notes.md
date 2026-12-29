## ZYQ v0.1.1

Security and robustness release. No new language features; the
v0.1 interfaces stay frozen.

### Fixed

- **Capability self-grant (critical):** a `# zyq: --allow-all`
  or `# zyq: --allow ...` script header no longer grants
  capabilities at runtime. Headers now declare requirements;
  only the user's explicit `--allow` / `--allow-all` grants,
  `--deny` and manifests stay restrictive. Proven by automated
  tests (`script_header_allow_all_cannot_self_grant`).
- **`zyq install` hardening:** install names are validated
  (path traversal, absolute paths and separators rejected),
  symlinked targets and directories are refused, and newly
  created install directories are forced to mode `0755`
  regardless of umask, with owner and permission checks on
  both creation and reuse paths.
- 22 audit fixes: memory accounting and native budgets,
  buffer limits, checked allocations, RangeVal/ListObj/
  DictObj/StreamCore encapsulation, bounded process cleanup
  and reap on interruption, budget-checked collection
  transforms and `group_by`.

### Verified

- 367 tests green in debug and release (`311` in v0.1.0),
  `cargo fmt` and `clippy -D warnings` clean, CI green on
  MSRV 1.85.1 and stable.
- Independent review of the fix set before merge.
- Release binaries built by GitHub Actions on native runners,
  smoke-tested before packaging.

### Binaries

Linux ARM64 (GNU and musl) and x86-64 (musl), same targets as
v0.1.0, with SHA-256 checksums in `SHA256SUMS`.

### Known limits

Install paths stay under `/usr/local`; no uninstall yet.
No network, regex, CSV, dates or modules in this scope.
