#!/bin/sh
# Local, account-free CI: every command on both supported toolchains.
set -u
status=0
run() {
    echo "== $*"
    "$@"
    code=$?
    echo "exit=$code"
    [ "$code" -eq 0 ] || status=1
}
for toolchain in 1.85.1 1.99.1; do
    echo "### toolchain $toolchain"
    run cargo "+$toolchain" fmt --all -- --check
    run cargo "+$toolchain" clippy --workspace --all-targets -- -D warnings
    run cargo "+$toolchain" test --workspace
    run cargo "+$toolchain" test --workspace --release
    run cargo "+$toolchain" build --release
done
exit "$status"
