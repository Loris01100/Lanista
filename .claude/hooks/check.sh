#!/bin/sh
# Stop: formats the workspace on every stop, since fmt.sh only follows Write and Edit
# and misses Rust files changed through Bash (the pre-commit hook would then refuse
# the developer's commit). Then, when Rust files or manifests changed in the working
# tree, runs clippy as CI does, then the whole test suite, and sends the errors back
# to Claude (exit 2) so it fixes them before handing off. Those two are skipped on the
# stop that follows such a fix, so it can never loop; formatting never sends anything
# back, so it runs on that stop too.
input=$(cat)
cd "$CLAUDE_PROJECT_DIR" || exit 0
cargo fmt --all >/dev/null 2>&1
if echo "$input" | grep -q '"stop_hook_active" *: *true'; then
    exit 0
fi
if [ -z "$(git status --porcelain -- '*.rs' '*Cargo.toml' 'clippy.toml' '*.snap' 'data/')" ]; then
    exit 0
fi
if ! output=$(cargo clippy --workspace --all-targets --color never -- -D warnings 2>&1); then
    echo "cargo clippy --workspace --all-targets -- -D warnings failed:" >&2
    echo "$output" | grep -E -A 12 '^(error|warning)' | head -150 >&2
    exit 2
fi
if ! output=$(cargo test --workspace --color never 2>&1); then
    echo "cargo test --workspace failed:" >&2
    echo "$output" | grep -E -A 15 '^(---- |error|test result: FAILED)' | head -150 >&2
    exit 2
fi
exit 0
