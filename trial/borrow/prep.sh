# b2 needs a `use` that the lab does not read
cd "$(dirname "$0")"; O=$(mktemp -d); (echo 'use std::cell::Cell;'; cat b2.rs) > $O/b2.rs
rustc +1.101.0 --edition 2024 $O/b2.rs -o $O/r 2>/dev/null; $O/r
SLICE_DUMP=1 SLICE=$PWD/b2.rs $DERUST -j1 --edition 2024 $O/b2.rs -o $O/n 2>&1 | grep -v "^  %\|places\|extra\|paths" | cut -c1-200 | head -60; $O/n
