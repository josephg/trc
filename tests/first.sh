#!/bin/bash
# tests/first.sh COMPILER: with our own library (for the real one: tests/std_images.py), the first compilations after an installation, when the image of core does not exist yet: several at once all work, and the image
# is the same every time. The libraries that one of them made are used by the others.
export RUSTC_BOOTSTRAP=1 # some of the tests need a feature
ulimit -t 20; d=$(mktemp -d); trap 'rm -rf "$d"' EXIT; cp $1 $d/derust; cd $d; bad=0
echo 'pub fn f() -> i32 { 1 }' > l.rs; echo 'fn main() { if l::f() != 1 { panic!() } }' > m.rs
for i in 1 2 3 4 5; do rm -f *.img *.rlib
  for k in 1 2 3 4; do ./derust --std own --crate-type lib --crate-name l l.rs -o l$k.rlib & done; wait
  for k in 1 2 3 4; do ./derust --std own --extern l=l$k.rlib m.rs -o m && ./m || bad=1; done; tail -c +25 $(ls *.img) | head -c 352 | shasum; tail -c +385 $(ls *.img) | shasum; done | paste - - > sums  # not the time of the file, which is in the head too
[ $(ls | grep -c 'img') = 1 ] || { echo "files are left over"; bad=1; }
echo "first compilation: $(sort -u sums | wc -l | tr -d ' ') images (want 1)"; [ $(sort -u sums | wc -l) = 1 ] || bad=1; exit $bad
