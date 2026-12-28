#!/bin/bash
# TRIAL 0h, on leaf: what is in the bodies of the 11 crates, and what the reader takes for one (instructions, answers known).
cd "$(dirname "$0")/../.." || exit 1
export RUSTFLAGS="-Ctarget-cpu=znver3 -Awarnings"
cargo build --release -q -p derust-body-lab --target-dir target/lower || exit 1
B=target/lower/release/derust-body-lab; D=/scratch/derust/joined/out
for c in bstr@1.12.1 hashbrown@0.17.2 serde_json@1.0.157 itertools@0.15.0 time@0.3.55 rayon@1.12.0 clap_builder@4.6.7 serde_core@1.0.230 regex_automata@0.4.19 syn@3.0.12 tokio@1.54.1; do
    (for r in 0 1 3; do echo "COUNT $c $r $(perf stat -x, -e instructions:u $B $D $c count $r 2>&1 >/dev/null | grep instructions | cut -d, -f1)"; done; $B $D $c shape) > target/lower/$c.shape &
done; wait
cat target/lower/*.shape
