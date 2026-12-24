#!/bin/bash
# Accesses through `read_volatile` and `write_volatile` all stay: each one adds a call to the code of `main`, also if the value is not used, or
# was read or is overwritten at once. They cannot change places as long as they are calls of fns that are not inlined.
# volatile.sh COMPILER
d=$(mktemp -d); trap 'rm -rf "$d"' EXIT
calls() {
  printf 'use std::ptr::{read_volatile as r, write_volatile as w}; static mut X: u32 = 1; fn main() { unsafe { let p = &raw mut X; %s } }\n' "$1" > "$d/a.rs"
  "$D" "$d/a.rs" -o "$d/a" || exit 1
  "$dis" -d "$d/a" | grep -cE '[[:space:]](bl|callq?)[[:space:]]'
}
dis=$(command -v llvm-objdump || ls "$(rustc --print sysroot)"/lib/rustlib/*/bin/llvm-objdump 2>/dev/null | head -1); dis=${dis:-objdump} # GNU's wants sections in ELF, and our files have none; macOS has LLVM's as objdump
D=$1; ops='w(p, 1); w(p, 1); r(p); r(p); w(p, r(p)); p.read_volatile(); p.write_volatile(2); p.write_volatile(3);'
few=$(calls 'w(p, 1); r(p); p.read_volatile(); p.write_volatile(3);'); all=$(calls "$ops")
# Without LLVM's nothing is checked on Linux; which calls there are does not depend on the target.
# What the callees call is in both programs once.
[ $few = 0 ] && [ $all = 0 ] && { echo 'volatile: skipped, objdump shows no code'; exit 0; }
[ $((all - few)) = 5 ] && echo "volatile: ok" || { echo "volatile: BAD: $few calls with 4 accesses, $all with 9"; exit 1; }
