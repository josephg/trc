#!/bin/bash
# link.sh COMPILER : programs that need other dynamic libraries than C's: one made here with `cc`, named by an attribute or by `-l`, also of a library crate; frameworks on a Mac.
D=$(cd "$(dirname "$1")" && pwd)/$(basename "$1"); T=$(mktemp -d); cd $T; ulimit -t 20; n=0; bad=0
command -v cc > /dev/null || { echo "NOT RUN: link: there is no cc"; rm -rf "$T"; exit 0; }
ok() { if [ "$2" = "$3" ]; then n=$((n + 1)); else echo "BAD link, $1: $2, not $3"; bad=1; fi; }
echo 'int twice(int x) { return 2 * x; } int counter = 5;' > dy.c
case $(uname) in Darwin) cc -dynamiclib dy.c -o libdy.dylib -install_name $T/libdy.dylib;; *) cc -shared -fPIC dy.c -Wl,-soname,libdy.so.1 -o libdy.so; ln -s libdy.so libdy.so.1;; esac || { echo "BAD link: cc"; rm -rf "$T"; exit 1; }
export LD_LIBRARY_PATH=$T
echo '#![crate_type = "lib"]
#[link(name = "dy")] extern "C" { fn twice(x: i32) -> i32; pub static mut counter: i32; }
pub fn four(x: i32) -> i32 { unsafe { twice(twice(x)) } }' > a.rs
echo 'extern crate a; extern "C" { fn printf(f: *const u8, ...) -> i32; fn strlen(s: *const u8) -> usize; }
fn main() { unsafe { a::counter += 1; printf(b"%d %d %d\n\0".as_ptr(), a::four(3), a::counter, strlen(b"abc\0".as_ptr()) as i32); } }' > m.rs
$D a.rs -L native=$T -o liba.rlib && $D m.rs --extern a=liba.rlib -L native=$T -o m; ok "attribute in a library" "$(./m)" "12 6 3"
# Two libraries that do not know each other, one of them with the attribute: one of them is compiled again, on the image of the other.
echo '#![crate_type = "lib"] pub fn five() -> i32 { 5 }' > z.rs; echo 'fn main() { std::process::exit(a::four(z::five()) - 20); }' > two.rs
$D z.rs -o libz.rlib && $D two.rs --edition 2021 --extern a=liba.rlib --extern z=libz.rlib -L native=$T -o two && ./two; ok "a library with the attribute on the image of another" $? 0
{ echo '#![crate_type = "lib"]'; for i in 1 2 3 4 5 6 7 8 9; do echo "pub fn f$i(x: i32) -> i32 { x * $i }"; done; echo 'pub fn five() -> i32 { 5 }'; } > z.rs
$D z.rs -o libz.rlib && $D two.rs --edition 2021 --extern a=liba.rlib --extern z=libz.rlib -L native=$T -o two && ./two; ok "the same with the other one larger" $? 0
sed 's/#\[link(name = "dy")\]//' a.rs > b.rs
$D b.rs --crate-name a -l dylib=dy -o liba.rlib && $D m.rs --extern a=liba.rlib -L $T -o m; ok "-l for a library" "$(./m)" "12 6 3"
$D b.rs --crate-name a -o liba.rlib && $D m.rs --extern a=liba.rlib -L $T -ldy -o m; ok "-l for the program" "$(./m)" "12 6 3"
so=$(ls libdy.dylib libdy.so 2> /dev/null); $D m.rs --extern a=liba.rlib -C link-arg=$T/$so -o m; ok "by its file" "$(./m)" "12 6 3"
case $(uname) in Linux) cc -shared -fPIC dy.c -o plain.so; $D m.rs --extern a=liba.rlib -C link-arg=$T/plain.so -o m; ok "by its file, which does not say its name" "$(cd / && $T/m)" "12 6 3";; esac
echo 'fn main() {}' > e.rs
says() { local e=$1; shift; ok "$*" "$($D e.rs "$@" -o e 2>&1 | grep -c "$e")" 1; }
says 'cannot find the library `nope`' -l nope; says 'could not find native static library `x`' -l static=x; says 'unknown library kind `odd`' -l odd=x
# Static libraries: data with pointers, calls in both directions, names of C's library, two files of which one needs the other, and one that nothing needs.
cat > s1.c <<'C'
#include <stdio.h>
#include <string.h>
#include <stdlib.h>
#include <errno.h>
extern int rust_cb(int); extern long rust_static; int other(const char *); extern const char *names[];
static int hidden = 40; int zeros[3000]; char common[64]; __attribute__((weak)) int weak(void) { return 1; }
static int add(int a, int b) { return a + b; } static int mul(int a, int b) { return a * b; }
int (*ops[])(int, int) = { add, mul }; const char *names[] = { "one", "two", "three" }; const char **second = &names[1]; int *in = &zeros[7]; int (*cb)(int) = rust_cb; int (*pr)(const char *, ...) = printf;
int sw(int x) { switch (x) { case 0: return 7; case 1: return 11; case 2: return 13; case 3: return 17; case 4: return 5; case 5: return 23; case 6: return 1; default: return -1; } }
int work(int x) { static double d = 1.5; hidden += x; zeros[7] = 3; strcpy(common, "abc"); d *= 2; errno = 0; char *m = malloc(10); sprintf(m, "%d", *in); int r = atoi(m); free(m);
  return ops[0](hidden, 1) * 100 + ops[1](r, 2) + rust_cb(x) + (int)rust_static + (int)strlen(common) + other(*second) + sw(x) + weak() + (int)d + cb(1) + errno; }
double fl(double x, float y) { return x * y + 0.25; }
struct big { long a, b, c; }; struct big mk(long a) { struct big b = { a, a + 1, a + 2 }; return b; }
void show(void) { pr("%s %s\n", names[2], *second); fflush(stdout); }
C
echo 'extern const char *names[]; extern int zeros[]; int other(const char *s) { return s[0] == 116 ? 1000 : names[0][0]; } __attribute__((weak)) int weak(void) { return 2; }' > s2.c
echo 'int nowhere(void); int unused(void) { return nowhere(); }' > s3.c
echo '#[repr(C)] pub struct Big { a: i64, b: i64, c: i64 }
#[link(name = "st", kind = "static")] extern "C" { fn work(x: i32) -> i32; fn fl(x: f64, y: f32) -> f64; fn mk(a: i64) -> Big; fn show(); static zeros: [i32; 3000]; static mut common: [u8; 64]; static names: [*const u8; 3]; fn sw(x: i32) -> i32; }
#[no_mangle] extern "C" fn rust_cb(x: i32) -> i32 { x * 3 } #[no_mangle] static mut rust_static: i64 = 9;
static F: unsafe extern "C" fn(i32) -> i32 = sw; static P: &[i32; 3000] = unsafe { &zeros };
fn main() { unsafe { rust_static += 1; let b = mk(5); assert!(work(2) == 5345 && fl(2.0, 1.5) == 3.25 && b.a + b.b + b.c == 18 && zeros[7] == 3 && P[7] == 3 && common[1] == 98 && *names[2] == 116 && F(3) == 17); show(); } }' > s.rs
for o in "-O2" "-O0" "-Os -fcommon"; do
  cc -fPIC $o -c s1.c s2.c s3.c && rm -f libst.a && ar rcs libst.a s3.o s2.o s1.o 2> /dev/null || { echo "BAD link: cc $o"; bad=1; }
  $D s.rs -L native=$T -o s; ok "static, $o" "$(./s)" "three two"
done
# A name that no library has is an error, as it is for a linker: else only the start of the program would tell. The arguments that allow it do.
case $(uname) in Linux) allow="--unresolved-symbols=ignore-all -z,undefs"; warn=--warn-unresolved-symbols;; *) allow=-undefined,dynamic_lookup; warn=-undefined,warning;; esac
echo 'extern "C" { fn nobody_has(); static NEITHER: i32; } mod m { pub fn by() { unsafe { super::nobody_has() } } } fn main() { m::by(); println!("{}", unsafe { NEITHER }); }' > un.rs
$D un.rs -o un > un.said 2>&1; ok "undefined: error" "$? $(grep -cF -e 'error: undefined symbol: `nobody_has`' -e '--> un.rs:1:17' -e '`nobody_has` is referenced by `un::m::by`' -e 'undefined symbol: `NEITHER`' -e '`NEITHER` is referenced by `un::main`' un.said)" "1 5"
for a in $allow $warn; do rm -f un; $D un.rs -C link-arg=-Wl,$a -o un > un.said 2>&1; ok "undefined: $a" "$? $(grep -c '^warning: undefined symbol' un.said) $(ls un)" "0 $([ $a = $warn ] && echo 2 || echo 0) un"; done
sed 's/fn main/#[allow(dead_code)] pub fn main_/; s/$/ fn main() {}/' un.rs > never.rs; $D never.rs -o never && ./never; ok "undefined, but never called" $? 0
if [ "$(uname)" = Linux ]; then
  # Newer than our table of names, which is that of glibc 2.17: the libraries of this machine know.
  echo 'extern "C" { fn gettid() -> i32; } fn main() { println!("{}", unsafe { gettid() } as u32 == std::process::id()); }' > tid.rs
  $D tid.rs -o tid; ok "a name of a newer libc" "$(./tid)" true
else
  # libSystem is no file, and the names of frameworks are in the SDK: also those that one hands on, and classes.
  echo '#[link(name = "Foundation", kind = "framework")] extern "C" { fn CFAbsoluteTimeGetCurrent() -> f64; fn mach_absolute_time() -> u64; #[link_name = "OBJC_CLASS_$_NSString"] static STRING: u8; }
  fn main() { unsafe { println!("{} {} {}", CFAbsoluteTimeGetCurrent() > 0.0, mach_absolute_time() > 0, &raw const STRING as usize != 0) } }' > fw.rs
  $D fw.rs -o fw; ok "names of the system" "$(./fw)" "true true true"
  sed 's/NSString/NSNoSuchClass/; s/fn mach_absolute_time/fn CFNoSuchThing(); fn mach_absolute_time/; s/unsafe {/unsafe { CFNoSuchThing();/' fw.rs > fw2.rs
  $D fw2.rs -o fw2 > un.said 2>&1; ok "undefined in a framework" "$? $(grep -cF -e 'symbol: `CFNoSuchThing`' -e 'symbol: `OBJC_CLASS_$_NSNoSuchClass`' un.said)" "1 2"
fi
# For FreeBSD the names of its libraries are known everywhere: also private ones, and those of the libraries that std names in any case.
echo 'extern "C" { fn openpty(); fn backtrace(); fn kvm_open(); fn __sys_read(); fn __error(); } fn main() { unsafe { openpty(); backtrace(); kvm_open(); __sys_read(); __error(); } }' > bsd.rs
$D bsd.rs --target x86_64-unknown-freebsd -o bsd > un.said 2>&1; ok "names of FreeBSD" "$? $(grep -v '^derust: ' un.said) $(for l in util.so.9 execinfo.so.1 kvm.so.7 memstat.so.3; do grep -ac "lib$l" bsd; done | tr '\n' ' ')" "0  1 1 1 0 "
$D un.rs --target x86_64-unknown-freebsd -o bsd > un.said 2>&1; ok "undefined for FreeBSD" "$? $(grep -c 'error: undefined symbol: `nobody_has`' un.said)" "1 1"
# For macOS those of libSystem and iconv are known everywhere. Those of other libraries are in an SDK: here one made for this.
mac() { SDKROOT=$1 $D $2 --target aarch64-apple-darwin -o mac > un.said 2>&1; echo "$? $(grep -v '^derust: ' un.said | grep -E '^(error|warning): undefined' | cut -d: -f1-3 | tr '\n' ' ')"; }
echo '#[link(name = "iconv")] extern "C" { fn iconv_open(); } extern "C" { fn mach_absolute_time(); fn arc4random(); #[link_name = "realpath$DARWIN_EXTSN"] fn path(); fn _Unwind_Backtrace(); static environ: usize; }
fn main() { unsafe { iconv_open(); mach_absolute_time(); arc4random(); path(); _Unwind_Backtrace(); println!("{}", environ); } }' > mac.rs
ok "names of macOS" "$(mac '' mac.rs)" "0 "; ok "undefined for macOS" "$(mac '' un.rs)" '1 error: undefined symbol: `nobody_has` '
echo '#[link(name = "CoreFoundation", kind = "framework")] extern "C" { fn CFAbsoluteTimeGetCurrent() -> f64; } fn main() { println!("{}", unsafe { CFAbsoluteTimeGetCurrent() }); }' > cf.rs
sed 's/CFAbs/CFNoAbs/g' cf.rs > cf2.rs; F=System/Library/Frameworks/CoreFoundation.framework; mkdir -p sdk/usr/lib sdk/$F
printf -- "--- !tapi-tbd\ntbd-version: 4\ntargets: [ arm64-macos ]\ninstall-name: '/usr/lib/libSystem.B.dylib'\n...\n" > sdk/usr/lib/libSystem.tbd
printf -- "--- !tapi-tbd\ntbd-version: 4\ntargets: [ arm64-macos ]\ninstall-name: '/$F/Versions/A/CoreFoundation'\nexports:\n  - targets: [ arm64-macos ]\n    symbols: [ _CFAbsoluteTimeGetCurrent, _CFOther ]\n...\n" > sdk/$F/CoreFoundation.tbd
ok "a framework in an SDK" "$(mac $T/sdk cf.rs) $(mac $T/sdk cf2.rs)" '0  1 error: undefined symbol: `CFNoAbsoluteTimeGetCurrent` '
if [ "$(uname)" != Darwin ]; then
  ok "a framework without an SDK" "$(mac '' cf.rs) $(grep -c 'of `/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation`, which may have it' un.said)" '0 warning: undefined symbol: `CFAbsoluteTimeGetCurrent`  1'
fi
echo 'extern "C" { fn twice(x: i32) -> i32; fn thrice(x: i32) -> i32; } fn main() { println!("{}", unsafe { twice(1) + thrice(1) }); }' > dy2.rs
$D dy2.rs -L $T -ldy -o dy2 > un.said 2>&1; ok "undefined in a dynamic library" "$? $(grep -c 'error: undefined symbol: `thrice`' un.said) $(grep -c 'symbol: `twice`' un.said)" "1 1 0"
# A fn that is never to be reached has no code, and its section is empty.
echo 'void never(void) { __builtin_unreachable(); } static int one = 1; int first(int x) { if (x > 100) never(); return x + one; } void (*held)(void) = never;' > n1.c
echo 'void never(void); int entry(int x) { extern int first(int); if (x == 77) never(); return first(x); }' > n2.c
cc -O1 -fno-inline -ffunction-sections -fPIC -c n1.c n2.c && rm -f libnv.a && ar rcs libnv.a n1.o n2.o 2> /dev/null
echo '#[link(name = "nv", kind = "static")] extern "C" { fn entry(x: i32) -> i32; } fn main() { println!("{}", unsafe { entry(4) }); }' > nv.rs
$D nv.rs -L native=$T -o nv; ok "an empty section" "$(./nv)" 5
# The global allocator of a program with a static library: its entry among the exports has no name. That it was looked up is only seen for sure by a compiler with assertions.
echo '#include <stdlib.h>
void *get(size_t n) { return malloc(n); } void drop_it(void *p) { free(p); }' > h.c; cc -c h.c && ar rcs libheap.a h.o 2> /dev/null
cat > h.rs <<'R'
use std::alloc::{GlobalAlloc, Layout};
#[link(name = "heap", kind = "static")] extern "C" { fn get(n: usize) -> *mut u8; fn drop_it(p: *mut u8); }
struct Heap;
unsafe impl GlobalAlloc for Heap {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { unsafe { get(l.size()) } }
    unsafe fn dealloc(&self, p: *mut u8, _: Layout) { unsafe { drop_it(p) } }
}
#[global_allocator] static HEAP: Heap = Heap;
fn main() { let l: Vec<u32> = (1..4).collect(); println!("{l:?}"); }
R
$D h.rs --edition 2021 -L native=$T -o h; ok "allocator from a static library" "$(./h)" "[1, 2, 3]"
# Fns of a static library that the loader calls before `main`, by their numbers, some before all of these on Linux, and at the end; beside constants and data with pointers.
cat > c1.c <<'C'
#include <stdio.h>
#include <stdlib.h>
int seen[4], at = 0; static int here = 7; int *there = &here;
__attribute__((constructor(200))) static void second(void) { seen[at++] = 200; }
#ifdef __linux__
static volatile int early = 0; static void before(int n, char **l, char **e) { early = at + 1; }
__attribute__((section(".preinit_array"), used)) static void (*list[])(int, char **, char **) = { before };
#else
static int early = 1;
#endif
__attribute__((constructor(101))) static void first(void) { seen[3] = early; seen[at++] = 101; }
static void last(void) { printf("at the end %d\n", *there); }
__attribute__((constructor)) static void third(void) { seen[at++] = here; atexit(last); }
C
echo '__attribute__((constructor)) static void other(void) { extern int unseen; unseen++; } int unseen;' > c2.c
echo '#[link(name = "ct", kind = "static")] extern "C" { static seen: [i32; 4]; static at: i32; static there: *const i32; } static N: std::sync::Mutex<Vec<u8>> = std::sync::Mutex::new(vec![]);
fn main() { N.lock().unwrap().push(1); unsafe { println!("{at} {seen:?} {}", *there); } }' > c.rs
cc -fPIC -O1 -c c1.c c2.c && rm -f libct.a && ar rcs libct.a c1.o c2.o 2> /dev/null || { echo "BAD link: cc"; bad=1; }
for o in "" "-O" "-g -C panic=unwind"; do $D c.rs $o -L native=$T -o c; ok "called before main $o" "$(./c)" "3 [101, 200, 7, 1] 7
at the end 7"; done
[ $(uname) != Darwin ] || { codesign -v c; ok "signature" $? 0; }
# A fn of another crate with a name for the linker is in a program only if its C library asks for it: what it calls need not be there else.
# On Linux what its library has under a name of C's is not taken for the memcmp of std.
echo 'int back(int); int asks(int n) { return back(n) + 1; }' > b1.c; echo 'int plain(int n) { return n * 2; }' > b2.c
[ $(uname) = Darwin ] || echo '#include <stddef.h>
int nobody(void); int memcmp(const void *a, const void *b, size_t n) { return nobody(); }' > b3.c
cc -fPIC -c b[123].c && rm -f libbk.a && ar rcs libbk.a b[123].o 2> /dev/null || { echo "BAD link: cc"; bad=1; }
for far in nowhere abs; do
echo "extern \"C\" { fn $far(n: i32) -> i32; } static T: [i32; 2] = [3, 4]; #[no_mangle] extern \"C\" fn back(n: i32) -> i32 { unsafe { $far(n) + T[1] } }" > bl.rs
$D bl.rs --crate-type lib -o libbl.rlib
echo '#[link(name = "bk", kind = "static")] extern "C" { fn plain(n: i32) -> i32; } extern crate bl; fn main() { println!("{}", unsafe { plain(4) }); }' > bm.rs
$D bm.rs --extern bl=libbl.rlib -L native=$T -o bm; ok "a fn that no C asks for, $far" "$(./bm)" 8; done
# The same beside an import that does not exist and that nothing reaches.
echo '#[link(name = "bk", kind = "static")] extern "C" { fn plain(n: i32) -> i32; } extern "C" { fn not_there(n: i32) -> i32; } extern crate bl;
static UNUSED: fn() -> i32 = calls; fn calls() -> i32 { unsafe { not_there(1) } } fn main() { println!("{}", unsafe { plain(4) }); }' > bm.rs
$D bm.rs --extern bl=libbl.rlib -L native=$T -o bm; ok "a fn that no C asks for beside a dead import" "$(./bm)" 8
echo '#[link(name = "bk", kind = "static")] extern "C" { fn plain(n: i32) -> i32; fn asks(n: i32) -> i32; } extern crate bl; fn main() { println!("{}", unsafe { plain(asks(-7)) }); }' > bm.rs
$D bm.rs --extern bl=libbl.rlib -L native=$T -o bm; ok "a fn that C asks for" "$(./bm)" 24
# Thread-local variables of a static library, also of another file of it, with and without -fPIC, and one that has to lie on 16 bytes; beside those of the program, one of which has to on 64.
cat > t1.c <<'C'
__thread int a = 5; static __thread long z; static __thread char big[64] __attribute__((aligned(16))); extern __thread long far;
int bump(void) { z += 2; big[3]++; far++; return a++ + z * 10 + big[3] * 100 + far * 1000; }
int lies(void) { return ((unsigned long)big & 15) == 0; }
C
echo '__thread long far = 6; __thread short last = 3; int *of(int n) { static __thread int l[9]; l[n] += last++; return l + n; }' > t2.c
echo '#[link(name = "tl", kind = "static")] extern "C" { fn bump() -> i32; fn lies() -> i32; fn of(n: i32) -> *mut i32; } fn all() -> (i32, i32, i32, i32) { unsafe { of(2); (bump(), bump(), lies(), *of(2)) } }
#[repr(align(64))] struct Wide(std::cell::Cell<u32>); static FAR: u32 = 40; thread_local! { static WIDE: Wide = const { Wide(std::cell::Cell::new(3)) }; static AT: std::cell::Cell<&u32> = const { std::cell::Cell::new(&FAR) }; static NONE: std::cell::Cell<[u64; 9]> = const { std::cell::Cell::new([0; 9]) }; }
fn own() -> (u32, u32, u64, bool) { WIDE.with(|w| { w.0.set(w.0.get() + 1); let mut l = NONE.get(); l[8] += 2; NONE.set(l); (w.0.get(), *AT.get(), l[8], &raw const *w as usize % if cfg!(target_os = "macos") { 16 } else { 64 } == 0) }) }
fn main() { for _ in 0..2 { println!("{:?}", all()); println!("{:?}", std::thread::spawn(all).join().unwrap()); println!("{:?} {:?}", own(), std::thread::spawn(own).join().unwrap()); } }' > t.rs
for f in "-O0 -fPIC" "-O2 -fPIC" "-O1 -fPIE"; do cc $f -c t1.c t2.c && rm -f libtl.a && ar rcs libtl.a t1.o t2.o 2> /dev/null || { echo "BAD link: cc"; bad=1; }
for o in "" "-O"; do $D t.rs $o -L native=$T -o t; ok "thread-local $f $o" "$(./t)" "(7125, 8246, 1, 7)
(7125, 8246, 1, 7)
(4, 40, 2, true) (4, 40, 2, true)
(9367, 10488, 1, 18)
(7125, 8246, 1, 7)
(5, 40, 4, true) (4, 40, 2, true)"; done; done
grep -v 'fn main' s.rs > sl.rs; echo 'pub fn go() -> i32 { unsafe { work(2) } }' >> sl.rs; echo 'extern crate sl; fn main() { assert!(sl::go() == 5344); }' > sm.rs
$D sl.rs --crate-type lib -o libsl.rlib 2> /dev/null; ok "a library without its static one" $? 1
$D sl.rs --crate-type lib -L $T -o libsl.rlib && $D sm.rs --extern sl=libsl.rlib -L $T -o sm && ./sm; ok "static, of a library" $? 0
$D e.rs -o /dev/null && $D e.rs --crate-type lib -o /dev/null && [ -c /dev/null ]; ok "into a device" $? 0
$D e.rs -lm -lc -lpthread -o e && ./e; ok "those of C" $? 0
if [ $(uname) = Darwin ]; then
  echo '#[link(name = "CoreFoundation", kind = "framework")] extern "C" { fn CFStringGetTypeID() -> usize; }
#[link(name = "z")] extern "C" { fn crc32(c: usize, p: *const u8, n: u32) -> usize; }
fn main() { unsafe { assert!(CFStringGetTypeID() > 0 && crc32(0, b"hello".as_ptr(), 5) == 0x3610a686); } }' > f.rs
  $D f.rs -o f && codesign -v f && ./f; ok "framework" $? 0
  # More than fit in front of the code.
  $D f.rs $(printf -- '-l %s ' z iconv xml2 sqlite3 bz2 ncurses curl resolv expat ffi) -o f && codesign -v f && ./f; ok "ten libraries" $? 0
else says 'only supported on Apple targets' -l framework=x; fi
rm -rf "$T"; [ $bad = 0 ] && echo "link: $n ok"; exit $bad
