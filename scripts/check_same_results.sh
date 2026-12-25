#!/usr/bin/env bash
# Shows that a refactoring changes no result: runs the same stocked tank with this working tree and
# with another commit, and compares every file they write, byte for byte.
# Usage: scripts/check_same_results.sh [commit, origin/main by default] [days, 1 by default]
set -euo pipefail
cd "$(dirname "$0")/.."
base=${1:-origin/main}
days=${2:-1}
work=$(mktemp -d)
trap 'git worktree remove --force "$work/tree" 2>/dev/null || true; rm -rf "$work"' EXIT
git worktree add --quiet --detach "$work/tree" "$base"
target=$PWD/target
cargo build --quiet --release -p reef-cli
cp "$target/release/reef-cli" "$work/new"
# Kept apart: cargo takes the crates of both trees for the same ones
(cd "$work/tree" && CARGO_TARGET_DIR="$target/base" cargo build --quiet --release -p reef-cli)
cp "$target/base/release/reef-cli" "$work/old"
stock=(--trochus 4 --cerith 4 --stomatella 3 --columbella 3 --nassarius 2 --nori 0.05
    --urchins 1 --cucumbers 1 --cleaner-shrimps 2 --fire-shrimps 1 --peppermint-shrimps 1 --firefish 1
    --corals 1 --hystrix 1 --montipora 1 --xenia 1 --briareum 1 --zoanthus 1
    --caulastrea 1 --torch 1 --hammer 1 --frogspawn 1
    --staghorn 1 --tenuis 1 --table-acropora 1 --humilis 1
    --discosoma 1 --rhodactis 1 --ricordea 1
    --sarcophyton 1 --lobophytum 1 --sinularia 1 --tree-sinularia 1)
for which in old new; do
    "$work/$which" run --days "$days" "${stock[@]}" --out "$work/out-$which" > "$work/$which.log" &
done
wait -n
wait -n
if diff -rq "$work/out-old" "$work/out-new"; then
    echo "Same results as $base after $days day(s)."
else
    echo "Results differ from $base." >&2
    exit 1
fi
