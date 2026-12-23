#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")"

capped() {
    if systemctl --user show-environment >/dev/null 2>&1; then
        systemd-run --user --scope -q -p MemoryMax=6G -p MemorySwapMax=0 "$@"
    else
        "$@"
    fi
}

cargo fmt --all --check
capped cargo clippy --locked --workspace --all-targets -- -D warnings
capped cargo test --locked --workspace
RUSTDOCFLAGS="-D warnings" capped cargo doc --locked --workspace --no-deps
capped cargo deny --locked check
capped cargo machete
