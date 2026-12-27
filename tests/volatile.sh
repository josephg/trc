#!/bin/bash
# Accesses through `read_volatile` and `write_volatile` all stay: each one is a call in the code of `main`, also if the value is not used, or
# was read or is overwritten at once. They cannot change places as long as they are calls of fns that are not inlined.
# volatile.sh COMPILER
D=$1
d=$(mktemp -d)
trap 'rm -rf "$d"' EXIT
# GNU's objdump wants sections in ELF, and our files have none.
dis=$(command -v llvm-objdump || ls "${RUSTUP_HOME:-$HOME/.rustup}"/toolchains/*/lib/rustlib/*/bin/llvm-objdump 2>/dev/null | head -1)
dis=${dis:-objdump}

# The number written first tells where `main` is; the calls from there to its end are counted.
cat > "$d/a.rs" <<'RS'
use std::ptr::{read_volatile as r, write_volatile as w};
static mut X: u32 = 1;
fn main() {
    unsafe {
        let p = &raw mut X;
        w(p, 0x1234567);
        w(p, 1);
        r(p);
        r(p);
        w(p, r(p));
        p.read_volatile();
        p.write_volatile(2);
        p.write_volatile(3);
    }
}
RS
"$D" --target x86_64-unknown-linux-gnu "$d/a.rs" -o "$d/a" || exit 1
"$dis" -d "$d/a" > "$d/code" 2> "$d/said"
grep -q 0x1234567 "$d/code" || { echo "NOT RUN: volatile: $dis shows no code: $(head -1 "$d/said")"; [ "$(uname)" != Linux ]; exit; }
n=$(sed -n '/0x1234567/,/[[:space:]]ret/p' "$d/code" | grep -cE '[[:space:]]callq?[[:space:]]')
[ "$n" = 9 ] && echo "volatile: ok" || { echo "volatile: BAD: $n calls for 9 accesses"; exit 1; }
