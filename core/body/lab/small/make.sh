#!/bin/sh
# Has rustc read `core.rs` and run `run.rs`, and prints where the two files of data for the tests lie:
#   q test --keep body-small=kept/made -- core/body/lab/small/make.sh; q data get body-small NEWFOLDER; then both belong beside this file
set -e; cd "$(dirname "$0")"; HERE=$PWD; V=1.101.0; TRIPLE=x86_64-unknown-linux-gnu
X=$(cd ../../../.. && pwd)/kept/small; rm -rf "$X/out" "$X/meta"; mkdir -p "$X/out" "$X/meta"
# the order of drops
{ echo "const LIST: &[fn()] = &["; sed -n '/^pub mod drops {/,$ s/^ *pub fn \([a-z_]*\)().*/programs::drops::\1,/p' programs.rs; echo "];"; } > "$X/list.rs"
SMALL_LIST="$X/list.rs" rustc +$V --edition 2024 --cap-lints=allow run.rs -o "$X/run"; "$X/run" > "$X/order.txt"
# which values live for ever: with `&'static` each of `no` must be refused, and nothing else
{ cat <<'R'
#![allow(unused, arithmetic_overflow, unconditional_panic)]
pub use std::{cell, ops, option};
pub mod ops_function { pub use std::ops::Fn; }
pub mod values { pub struct R(pub i32); impl Drop for R { fn drop(&mut self) {} } pub fn make(n: i32) -> R { R(n) } }
fn main() {}
R
echo 'pub mod forever {'; sed -e '/^\/\/!/d; s/crate::ops::function::/crate::ops_function::/; s/crate::ops::range::/crate::ops::/' -e '/^pub mod no {/,/^}/ s/: &\(.*\) = /: \&'"'static"' \1 = /' forever.rs; echo '}'; } > "$X/forever.rs"
rustc +$V --edition 2024 --cap-lints=allow --error-format=short "$X/forever.rs" --emit=metadata -o "$X/forever.meta" 2> "$X/forever.err" && { echo "no function is refused"; exit 1; }
WANTED=$(sed -n '/^pub mod no {/,/^}/p' forever.rs | grep -c "pub fn"); FOUND=$(grep -c "E0716" "$X/forever.err"); ALL=$(grep -c "error\[" "$X/forever.err")
[ "$WANTED/$WANTED" = "$FOUND/$ALL" ] || { echo "of $WANTED functions rustc refuses $FOUND, with $ALL errors:"; cat "$X/forever.err"; exit 1; }
# which functions are refused, and in which lines. A second file, as rustc looks for the errors of borrows only if there are no others.
for NAME in verdicts borrows; do
{ cat $NAME.rs; echo 'use names::*; fn main() {} pub mod clone { pub use std::clone::Clone; } pub mod marker { pub use std::marker::{Copy, PhantomData, Sync}; } pub mod ops { pub mod deref { pub use std::ops::Deref; } }'
  echo "#[path = \"$HERE/names.rs\"] pub mod names;"; } > "$X/$NAME.rs"
RUSTC_BOOTSTRAP=1 rustc +$V --edition 2024 --cap-lints=allow --error-format=short -Zcrate-attr="feature(never_type)" "$X/$NAME.rs" --emit=metadata -o "$X/$NAME.meta" 2> "$X/$NAME.err" || true
sed -n 's/^\([0-9]*\):.*\/\/~ \(E[0-9]*\)$/\1 \2/p' <<L > "$X/wanted"
$(grep -n '//~ E' $NAME.rs)
L
sed -n 's/^[^:]*:\([0-9]*\):.*error\[\(E[0-9]*\)\].*/\1 \2/p' "$X/$NAME.err" | sort -n | uniq > "$X/found"
diff "$X/wanted" "$X/found" || { echo "$NAME.rs says < and rustc >"; cat "$X/$NAME.err"; exit 1; }
done
# what rustc says of each body
DEV=$(../rustc_dev.sh $V $TRIPLE); LIB=$(rustc +$V --print sysroot)/lib
RUSTC_BOOTSTRAP=1 rustc +$V --edition 2024 --cap-lints=allow -Copt-level=1 ../dump/main.rs -o "$X/dump" -L "$DEV" -Clink-arg=-L"$LIB" -Clink-arg=-Wl,-rpath,"$LIB"
export LAB_OUT="$X/out" LAB_CRATES=core LAB_MEND="$HERE/../std_mend.py" CARGO_PKG_VERSION=0.0.0 RUSTC_BOOTSTRAP=1
"$X/dump" "$(rustc +$V --print sysroot)/bin/rustc" --crate-name core --edition 2024 --crate-type lib --emit=metadata --out-dir "$X/meta" core.rs 2>&1 | head -60
head -40 "$X"/out/*.err
for n in 1:alloc::boxed::Box 2:alloc::vec::Vec 3:alloc::string::String; do echo "D 9000000${n%%:*} fffffffffffffffe000000000000000${n%%:*} ${n#*:}"; done >> "$X/out/core@0.0.0+own.world"
cat "$X"/out/*.counts
# Of the crate as others see it only the first line is read.
{ echo "==== core@0.0.0.world"; grep "^sees " "$X/out/core@0.0.0.world"; for f in core@0.0.0+own.world core@0.0.0+own.bodies core@0.0.0.rs; do echo "==== $f"; cat "$X/out/$f"; done; } > "$X/facts.txt"
mkdir -p "$X/../made"; cp "$X/facts.txt" "$X/order.txt" "$X/../made"; wc "$X/facts.txt" "$X/order.txt"; head -60 "$X/order.txt"
