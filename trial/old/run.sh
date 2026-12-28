cd "$(dirname "$0")/../old"; O=$(mktemp -d)
for c in "$@"; do echo "=== $c"; SLICE=$c.rs SLICE_OLD=1 SLICE_DUMP=1 VERIFY=2 $DERUST -O -j1 --edition 2024 $c.rs -o $O/x 2>&1 | grep -v "extra\|paths" | cut -c1-140; done
