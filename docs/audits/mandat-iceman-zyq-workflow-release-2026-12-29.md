# Mandat Iceman — workflow release ZYQ v0.1.1 (GO Rom 2026-12-29)

Le push du workflow par Muse est bloqué : 403, l'intégration
GitHub n'a pas la permission workflows. Iceman pousse les deux
fichiers ci-dessous tels quels sur `release/v0.1.1`
(tête `e1ae5c4`), commit `ci(release): build 3 cibles natif,
smoke, SHA256SUMS, publication sur tag`, puis rapporte le run
Release déclenché par le push de branche : verdict des trois
jobs, tailles des artefacts. Aucune fusion, tag ni release :
GO distincts de Rom ensuite.

## Fichier 1 : `.github/workflows/release.yml`

```yaml
name: Release

# Builds the three published Linux binaries on native runners.
# A push to a release/** branch builds and smoke-tests the
# artifacts only; pushing a v* tag also publishes the GitHub
# release with SHA256SUMS. Official actions only.

on:
  push:
    branches: ["release/**"]
    tags: ["v*"]
  workflow_dispatch:

permissions:
  contents: write

jobs:
  build:
    strategy:
      fail-fast: false
      matrix:
        include:
          - target: aarch64-unknown-linux-gnu
            runner: ubuntu-24.04-arm
            musl: false
          - target: aarch64-unknown-linux-musl
            runner: ubuntu-24.04-arm
            musl: true
          - target: x86_64-unknown-linux-musl
            runner: ubuntu-latest
            musl: true
    runs-on: ${{ matrix.runner }}
    steps:
      - uses: actions/checkout@v4
      - name: Install toolchain and target directly with rustup
        run: |
          rustup toolchain install stable --profile minimal
          rustup default stable
          rustup target add "${{ matrix.target }}"
      - name: Install musl linker
        if: matrix.musl
        run: sudo apt-get update && sudo apt-get install -y musl-tools
      - name: Build release binary
        run: cargo build --release --locked --target "${{ matrix.target }}" -p zyq-cli
      - name: Smoke test
        run: |
          bin="target/${{ matrix.target }}/release/zyq"
          "$bin" --version
          test "$("$bin" -e '2+3*4')" = "14"
      - name: Package
        run: |
          version="$(grep -m1 '^version = ' Cargo.toml | cut -d'"' -f2)"
          mkdir -p dist
          cp "target/${{ matrix.target }}/release/zyq" \
             "dist/zyq-v${version}-${{ matrix.target }}"
          chmod 755 "dist/zyq-v${version}-${{ matrix.target }}"
          ls -l dist
      - uses: actions/upload-artifact@v4
        with:
          name: zyq-${{ matrix.target }}
          path: dist/
          if-no-files-found: error

  publish:
    if: startsWith(github.ref, 'refs/tags/v')
    needs: build
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: actions/download-artifact@v4
        with:
          path: dist
          merge-multiple: true
      - name: Checksums and release
        env:
          GH_TOKEN: ${{ github.token }}
        run: |
          cd dist
          sha256sum zyq-* > SHA256SUMS
          cat SHA256SUMS
          gh release create "${{ github.ref_name }}" zyq-* SHA256SUMS \
            --title "ZYQ ${{ github.ref_name }}" \
            --notes-file ../.github/release-notes.md
```

## Fichier 2 : `.github/release-notes.md`

```markdown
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

- 367 tests green in debug and release (311 in v0.1.0),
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
```
