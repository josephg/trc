#!/bin/bash
# tests/std_images.sh COMPILER [OPTIONS..] : `--std real` deletes images that other builds of the compiler have left next to it, and nothing else. See `old` in core/src/realstd.rs.
D=$(cd "$(dirname "$1")" && pwd)/$(basename "$1"); shift; T=$(mktemp -d) || exit 2; trap 'rm -rf "$T"' EXIT; cd "$T" || exit 2
echo 'fn main() { println!("hello"); }' > h.rs; mkdir a b; cp "$D" a/derust; cp "$D" b/derust
a/derust --std real "$@" h.rs -o h 2> /dev/null || { echo "std images: they cannot be made"; exit 1; }
echo "pub fn f() {}" > l.rs; a/derust --crate-type lib l.rs -o libcfg_if && [ -s libcfg_if ] || { echo "std images: no image to try with"; exit 1; }
I=$(echo a/derust-std-*); t=${I#a/derust-std-????????????????-}; own=b/${I#a/}; n() { echo "b/derust-std-$1-$t"; }
m() { mkdir "$1"; cp libcfg_if "$1/"; echo 'images of the library of Rust, made by derust' > "$1/lock"; touch -t 202001010000 "$1/lock"; }
m "$(n 0000000000000001)"; m "$(n 0000000000000002)"; cp libcfg_if "$(n 0000000000000002)/libcore.123-4" # old ones, one of a compiler that was killed
m "$(n 0000000000000003)-O"                                                                                    # and one for `-O`
m "$(n 1000000000000001)"; touch "$(n 1000000000000001)/lock"                                               # made today
m "$(n 1000000000000002)"; echo x > "$(n 1000000000000002)/mine.txt"                                         # something else in it
m "$(n 1000000000000003)"; echo x > "$(n 1000000000000003)/libstd"                                           # that is no image
m "$(n 1000000000000004)"; echo x > "$(n 1000000000000004)/lock"; touch -t 202001010000 "$(n 1000000000000004)/lock" # no mark
m "$(n 10000000000000zz)"; m b/derust-std-6; m b/derust-std-1000000000000005-other                           # other names
m b/real; ln -s real "$(n 1000000000000006)"                                                                 # a link
m "$(n 1000000000000007)"; mv "$(n 1000000000000007)/libcfg_if" b/away; ln -s ../away "$(n 1000000000000007)/libcfg_if" # a link in it
ls -R b > before; b/derust --std real "$@" h.rs -o h 2> /dev/null && [ "$(./h)" = hello ] || { echo "std images: no program"; exit 1; }
[ -e "$own/libstd" ] || { echo "std images: not next to the compiler"; exit 1; }
rm -rf "$own"; ls -R b > after; r=$(diff before after | grep '^[<>] b/' | sed 's/.*std-\(0*[0-9]\)-.*/\1/' | tr '\n' ' ')
[ "$r" = "0000000000000001 0000000000000002 0000000000000003 " ] && echo "std images: ok" || { echo "std images: gone or new: $r"; diff before after; exit 1; }
