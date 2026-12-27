#!/bin/bash
# tests/strip.sh COMPILER [FLAG..], on Linux: programs with a symbol table still run after the tools that take parts away, and catch panics.
[ $# -ge 1 ] || { sed -n 2p "$0"; exit 2; }
[ "$(uname)" = Linux ] || { echo "NOT RUN: strip: only on Linux"; exit 0; }
compiler=$1; shift
work=$(mktemp -d) || exit 2
trap 'rm -rf "$work"' EXIT
cd "$work" || exit 2
ulimit -t 20
cat > p.rs <<'R'
static mut N: [u64; 100] = [0; 100];
static TEXT: &str = "static";
thread_local! { static OWN: std::cell::Cell<u32> = const { std::cell::Cell::new(6) }; static ZERO: std::cell::Cell<[u32; 9]> = const { std::cell::Cell::new([0; 9]) }; }
#[inline(never)]
fn at(v: &[i32], i: usize) -> i32 { v[i] }
fn main() {
    unsafe { N[3] = 4; }
    let r = std::panic::catch_unwind(|| at(&[1, 2], 5));
    println!("{} {} {} {} {}", r.is_err(), unsafe { N[3] }, TEXT, OWN.get(), ZERO.get()[8]);
}
R
bad=
"$compiler" "$@" -g p.rs -o p || exit 1
for tool in "strip -g" "strip" "strip --strip-unneeded" "objcopy --strip-debug" "eu-strip"; do
    command -v ${tool%% *} > /dev/null || continue
    $tool p -o s 2> err || [ "${tool%% *}" = objcopy ] || { bad=1; echo "FAIL $tool: $(head -1 err)"; continue; }
    [ "${tool%% *}" != objcopy ] || objcopy --strip-debug p s 2> err
    [ ! -s err ] || { bad=1; echo "FAIL $tool says: $(head -1 err)"; }
    [ "$(./s 2> /dev/null)" = "true 4 static 6 0" ] || { bad=1; echo "FAIL $tool: the program no longer works"; }
    rm -f s
done
if command -v readelf > /dev/null; then
    readelf -aW p > /dev/null 2> err
    [ ! -s err ] || { bad=1; echo "FAIL readelf says: $(head -1 err)"; }
fi
if command -v gdb > /dev/null; then
    timeout 60 gdb -nx -batch -ex "break p.rs:5" -ex run -ex bt p 2> /dev/null | grep -q "^#.*p::main" || { bad=1; echo "FAIL gdb does not see the caller"; }
fi
[ ! "$bad" ]
