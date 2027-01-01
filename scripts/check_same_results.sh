#!/usr/bin/env bash
# Shows that a refactoring changes no result: runs the same tanks with this working tree and with another commit, and
# compares every file they write, byte for byte.
# The first tank gets one of everything that can be stocked. The second goes on from its checkpoint with a refugium,
# skimmers, dosing and care of the glass, so that loading is checked too.
# Last, the animals of the first tank move as in the viewer, with the example `motion` of reef-core.
# It also says how much processor time each took, to notice a refactoring that makes the simulation slower. Both run
# side by side, so the times compare with each other but not with those of another day.
# Usage: scripts/check_same_results.sh [commit, origin/main by default] [days, 1 by default]
set -euo pipefail
cd "$(dirname "$0")/.."
base=${1:-origin/main}
days=${2:-1}
work=$(mktemp -d)
trap 'git worktree remove --force "$work/tree" 2>/dev/null || true; rm -rf "$work"' EXIT
git worktree add --quiet --detach "$work/tree" "$base"
target=$PWD/target
build() {
    cargo build --quiet --release -p reef-cli
    cargo build --quiet --release -p reef-core --example motion
    cp "$CARGO_TARGET_DIR/release/reef-cli" "$work/$1"
    cp "$CARGO_TARGET_DIR/release/examples/motion" "$work/$1-motion"
}
CARGO_TARGET_DIR=$target build new
# A commit from before the example existed gets it from here
example=crates/reef-core/examples/motion.rs
[[ -e $work/tree/$example ]] || cp "$example" "$work/tree/$example"
# Kept apart: cargo takes the crates of both trees for the same ones
(cd "$work/tree" && CARGO_TARGET_DIR=$target/base build old)

# One of each entry of `STOCK` that the other commit knows
mapfile -t species < <(sed -n 's/^ *arg: "\([a-z-]*\)",$/\1/p' "$work/tree/crates/reef-core/src/stock.rs")
if ((${#species[@]} == 0)); then
    echo "Found no species in stock.rs of $base." >&2
    exit 1
fi
stock=(--nori 0.05)
for s in "${species[@]}"; do
    stock+=("--$s" 1)
done
equipment=(--refugium 60 --skimmer 200 --surface-skimmer 100 --lamp sun
    --limewater 50 --two-part 0.5 --water-change 10 --water-change-days 1
    --scrape-glass 1 --wipe-glass 1)

run_both() {
    local out=$work/out-$1
    "$work/$1" run --days "$days" "${stock[@]}" --out "$out/stocked"
    "$work/$1" run --days "$days" --resume "$out/stocked/state.reef" "${equipment[@]}" --out "$out/equipped"
    "$work/$1-motion" "$out/stocked/state.reef" > "$out/motion.txt"
}
# Not `run_both ... || ...`, which would keep `set -e` from stopping it
pids=()
for which in old new; do
    (
        run_both "$which"
        times > "$work/$which.time"
    ) > "$work/$which.log" 2>&1 &
    pids+=($!)
done
for pid in "${pids[@]}"; do
    wait "$pid" || { tail -n 5 "$work"/*.log >&2; exit 1; }
done
echo "Processor time (user, system): old $(tail -n 1 "$work/old.time"), new $(tail -n 1 "$work/new.time")"
if diff -rq "$work/out-old" "$work/out-new"; then
    echo "Same results as $base after $days day(s) with one each of ${#species[@]} species, and as many days with equipment."
else
    echo "Results differ from $base." >&2
    exit 1
fi
