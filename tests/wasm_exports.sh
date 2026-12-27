#!/bin/bash
# wasm_exports.sh COMPILER : fns with a name for the linker are exports of a wasm program; `cdylib`, a program without `main`; `#[link(wasm_import_module)]`.
export RUSTC_BOOTSTRAP=1 # for `-Z`
D=$1; T=$(mktemp -d); W=${WASMTIME:-$(command -v wasmtime)}; n=0 bad=0
cat > $T/js.rs <<'R'
#[no_mangle] pub extern "C" fn host(x: i32) -> i64 { x as i64 + 41 } #[export_name = "other name"] pub extern "C" fn o() -> f64 { 2.5 }
R
cat > $T/a.rs <<'R'
#[no_mangle] pub fn a() {} static mut N: u32 = 6; mod m { #[no_mangle] extern "C" fn b(x: u32) -> u32 { x + unsafe { super::N += 1; super::N } } }
#[export_name = "zz"] fn c() -> i64 { unsafe { host(1) + (h2() * 2.0) as i64 } }
#[link(wasm_import_module = "js")] extern "C" { fn host(x: i32) -> i64; #[link_name = "other name"] fn h2() -> f64; }
R
cp $T/a.rs $T/m.rs; echo 'fn main() {}' >> $T/m.rs
ok() { n=$((n+1)); [ "$1" = "$2" ] || { echo "BAD wasm_exports, $t: '$1', not '$2'"; bad=1; }; }
for t in wasm32-unknown-unknown wasm32-wasip1; do
  $D --target $t --crate-type cdylib $T/js.rs -o $T/js.wasm && $D --target $t --crate-type cdylib --crate-name lib_a --out-dir $T $T/a.rs && $D --target $t $T/m.rs -o $T/m.wasm || { echo "BAD wasm_exports: does not compile"; exit 1; }
  for p in lib_a m; do ok "$(perl -e 'alarm 10; exec @ARGV' $W run --preload js=$T/js.wasm --invoke b $T/$p.wasm 3 2>/dev/null)" 10; ok "$(perl -e 'alarm 10; exec @ARGV' $W run --preload js=$T/js.wasm --invoke zz $T/$p.wasm 2>/dev/null)" 47; done
  ok "$($D --target $t --crate-name x --crate-type cdylib --print file-names - < /dev/null)" x.wasm
done
# A fn that nobody defines is an import only if the program names the module that has it, or if linker arguments allow it. What compiler_builtins has is there also without WASI.
echo 'extern "C" { fn nobody_has(x: i32) -> i32; } #[no_mangle] pub extern "C" fn f() -> i32 { unsafe { nobody_has(1) } }' > $T/un.rs
echo 'extern "C" { fn strlen(s: *const u8) -> usize; fn bcmp(a: *const u8, b: *const u8, n: usize) -> i32; fn memset(a: *mut u8, v: i32, n: usize) -> *mut u8; fn memmove(a: *mut u8, b: *const u8, n: usize) -> *mut u8; }
#[no_mangle] pub extern "C" fn f(x: i32) -> i32 { let mut a = [x as u8; 6]; unsafe { memset(a.as_mut_ptr().add(4), 0, 2); let p = a.as_mut_ptr(); memmove(p, p.add(1), 5); (strlen(p) as i32) * 10 + (bcmp(p, p.add(1), 2) == 0) as i32 } }' > $T/mem.rs
for t in wasm32-unknown-unknown wasm32-wasip1; do
  $D --target $t --crate-type cdylib $T/un.rs -o $T/un.wasm > $T/un.said 2>&1; ok "$? $(grep -cF -e 'error: undefined symbol: `nobody_has`' -e '`nobody_has` is referenced by `un::f`' $T/un.said)" "1 2"
  for a in --allow-undefined --import-undefined; do $D --target $t --crate-type cdylib $T/un.rs -C link-arg=$a -o $T/un.wasm; ok "$?" 0; done
  $D --target $t --crate-type cdylib $T/mem.rs -o $T/mem.wasm; ok "$(perl -e 'alarm 10; exec @ARGV' $W run --invoke f $T/mem.wasm 7 2>/dev/null)" 31
done
# What nobody calls is not in a module: the code for panics only if something can panic, and none if that is only a trap.
t=wasm32-unknown-unknown
echo '#[no_mangle] pub extern "C" fn add(a: i32, b: i32) -> i32 { a + b }' > $T/add.rs
size() { $D --target $t --crate-type cdylib "$@" $T/add.rs -o $T/add.wasm && [ $(wc -c < $T/add.wasm) -lt 1000 ] && echo small; }
add() { perl -e 'alarm 10; exec @ARGV' $W run --invoke add $T/add.wasm "$@" 2> /dev/null || echo trap; }
ok "$(size -O)" small; ok "$(add 2 3)" 5
ok "$(size -Z unstable-options -C panic=immediate-abort)" small; ok "$(add 2 3)" 5; ok "$(add 2147483647 1)" trap
# WASI has code for the end of a program.
t=wasm32-wasip1; ok "$($D --target $t --crate-type cdylib -O $T/add.rs -o $T/add.wasm && [ $(wc -c < $T/add.wasm) -lt 4000 ] && echo small)" small
# The names for the ends of the data and of the heap: each has its value, and none lies on data of the program.
cat > $T/ends.rs <<'R'
unsafe extern "C" { static __data_end: u8; static __heap_base: u8; static __heap_end: u8; }
static mut ROOM: [u8; 100000] = [0; 100000];
static mut WORDS: [u32; 4] = [1, 2, 3, 4];
#[inline(never)] fn ends() -> [usize; 3] { unsafe { [&raw const __data_end as usize, &raw const __heap_base as usize, &raw const __heap_end as usize] } }
fn main() {
    let [data, base, end] = std::hint::black_box(ends as fn() -> [usize; 3])();
    let (room, words) = (&raw const ROOM as usize, &raw const WORDS as usize);
    println!("{} {} {} {} {:?}", words + 16 <= data, data <= room && room + 100000 <= base, base <= end, end % 65536, unsafe { WORDS });
}
R
for o in "" -O; do $D --target $t --edition 2024 $o $T/ends.rs -o $T/ends.wasm; ok "$(perl -e 'alarm 10; exec @ARGV' $W run $T/ends.wasm)" "true true true 0 [1, 2, 3, 4]"; done
# What only code calls that never runs is not asked for: the module would not start.
cat > $T/nowhere.rs <<'R'
extern "C" { fn nowhere(x: u32, y: f64) -> u64; }
pub unsafe fn unused() -> u64 { nowhere(3, 1.0) }
fn main() { println!("{}", std::env::args().count()); }
R
for o in "" -O; do $D --target $t $o $T/nowhere.rs -o $T/nowhere.wasm; ok "$(perl -e 'alarm 10; exec @ARGV' $W run $T/nowhere.wasm 2>&1)" 1; done
rm -rf "$T"; [ $bad = 0 ] && echo "wasm exports: $n ok"
