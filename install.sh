#!/bin/sh
set -eu

PREFIX="${PREFIX:-/usr/local}"
BINDIR="$PREFIX/bin"

if ! command -v cargo >/dev/null 2>&1; then
  echo "error: cargo is required to build zyq (install Rust: https://rustup.rs)" >&2
  exit 1
fi

echo "==> Building zyq (release)..."
cargo build --release -p zyq-cli

echo "==> Installing to $BINDIR/zyq"
mkdir -p "$BINDIR"
install -m 0755 target/release/zyq "$BINDIR/zyq"

echo "==> Done. Installed: $(command -v zyq 2>/dev/null || echo "$BINDIR/zyq")"
