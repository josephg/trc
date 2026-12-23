#!/bin/bash
# link.sh COMPILER : programs that need other dynamic libraries than C's: one made here with `cc`, named by an attribute or by `-l`, also of a library crate; frameworks on a Mac.
D=$(cd "$(dirname "$1")" && pwd)/$(basename "$1"); T=$(mktemp -d); cd $T; ulimit -t 20; n=0; bad=0
command -v cc > /dev/null || { echo "link: skipped, no cc"; rm -rf "$T"; exit 0; }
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
sed 's/#\[link(name = "dy")\]//' a.rs > b.rs
$D b.rs --crate-name a -l dylib=dy -o liba.rlib && $D m.rs --extern a=liba.rlib -L $T -o m; ok "-l for a library" "$(./m)" "12 6 3"
$D b.rs --crate-name a -o liba.rlib && $D m.rs --extern a=liba.rlib -L $T -ldy -o m; ok "-l for the program" "$(./m)" "12 6 3"
echo 'fn main() {}' > e.rs
says() { local e=$1; shift; ok "$*" "$($D e.rs "$@" -o e 2>&1 | grep -c "$e")" 1; }
says 'cannot find the library `nope`' -l nope; says 'unsupported: linking the static library `x`' -l static=x; says 'unknown library kind `odd`' -l odd=x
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
