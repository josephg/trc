#!/bin/bash
# tools/routines.sh COMPILER [--check]: compiles core/src/lib/routines.rs for all targets and writes core/src/routines.rs, or checks that this is what it is.
# After a change of our calling convention or a new routine: build, run this, build again.
cd "$(dirname "$0")/.."; o=$(mktemp)
for t in aarch64-apple-darwin x86_64-unknown-linux-gnu wasm32-unknown-unknown; do "$1" core/src/lib/routines.rs -o /dev/null --target $t -j 1 --routines || exit 1; done | python3 -c '
import sys
l = sys.stdin.read().split("\n"); i = 0; names = None; code = []
while i < len(l) and l[i]:
    arch, n = map(int, l[i].split()); rows = [x.split(" ") for x in l[i + 1:i + 1 + n]]; i += 1 + n
    names = names or [r[0] for r in rows]; assert names == [r[0] for r in rows] and arch == len(code)
    code.append(rows)
print("//! Made by tools/routines.sh from core/src/lib/routines.rs: the runtime that programs get if they need it. By `target::Arch` and number: code, signature on\n//! wasm, relocations (`NONE`: the panic routine).\n#![cfg_attr(rustfmt, rustfmt_skip)]\n#![allow(dead_code)] // some are only called by others\nuse crate::glob::NONE;")
for i, n in enumerate(names): print(f"pub const {n[3:].upper()}: u32 = {i};")
print(f"pub const N: u32 = {len(names)};")
print("pub const NAMES: [&str; N as usize] = [" + ", ".join(f"\"{n[3:]}\"" for n in names) + "];")
print(f"/// Where the address behind the call is while it calls another, see `Emit::up`.\npub static UP: [[u32; N as usize]; {len(code)}] = [" + ", ".join("[" + ", ".join("NONE" if r[4] == "4294967295" else r[4] for r in a) + "]" for a in code) + "];")
w = lambda i: "[" + ", ".join("[" + ", ".join("NONE" if r[i] == "4294967295" else r[i] for r in a) + "]" for a in code) + "]"
print(f"/// See `Emit::word`.\npub static FRAME: [[u32; N as usize]; {len(code)}] = {w(5)};")
print("type Routine = (&\x27static [u8], u64, &\x27static [(u32, u32)]);")
print(f"pub static CODE: [[Routine; {len(names)}]; {len(code)}] = [")
for a in code:
    print("  [")
    for n, h, s, r, _, _ in a:
        r = ", ".join("(%s, %s)" % (x.split(":")[0], "NONE" if x.split(":")[1] == "4294967295" else x.split(":")[1]) for x in r.split(",") if x)
        b = "".join("\\x" + h[j:j + 2] for j in range(0, len(h), 2))
        print(f"    (b\"{b}\", {s}, &[{r}]), // {n}")
    print("  ],")
print("];")' > $o || exit 1
if [ "$2" = --check ]; then cmp $o core/src/routines.rs && echo "routines: up to date"; r=$?; else cp $o core/src/routines.rs; r=$?; fi; rm -f $o; exit $r
