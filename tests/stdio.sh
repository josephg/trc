#!/bin/bash
# tests/stdio.sh COMPILER: stdout and stderr as with rustc: what comes in which order into one file, what `exit`, `abort` and a panic do with a line that
# has not ended, and what happens if nobody reads, nothing fits or the file is closed.
. "$(dirname "$0")/../tools/rustversion.sh"
export RUSTC_BOOTSTRAP=1 # some of the tests need a feature
ulimit -t 20 -c 0; cc=$1; d=$(mktemp -d); trap 'rm -rf "$d"' EXIT; bad=0 n=0
cat > $d/s.rs <<'X'
struct S; impl std::fmt::Display for S { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { print!("[in]"); f.write_str("S")?; println!("[line]"); f.write_str("T\n") } }
struct D; impl Drop for D { fn drop(&mut self) { println!("drop"); } }
fn main() {
    let _d = if cfg!(d) { None } else { Some(D) };
    if cfg!(a) { print!("a"); eprint!("b"); println!("c"); eprintln!("d"); print!("e\nf"); eprint!("g"); }
    if cfg!(b) { print!("not ended"); std::process::exit(7) }
    if cfg!(c) { println!("line"); print!("lost"); std::process::abort() }
    if cfg!(d) { for i in 0..20000 { println!("line {i} {}", "x".len() * 7); } eprintln!("not here"); }
    if cfg!(e) { print!("part"); let x: Option<i32> = None; x.unwrap(); }
    if cfg!(f) { for _ in 0..40 { print!("{:1$}", "w", 500); } eprint!("|"); println!(); eprint!("|"); print!("{:2000}\n{:5}", "p", "q"); eprint!("|"); print!("{:1020}", 1); eprint!("|"); print!("{:4}", 1); eprint!("|"); print!("\n\n5"); eprint!("|"); }
    if cfg!(g) { println!("a{}b{}", S, S); eprint!("{}", S); }
}
X
export RUST_BACKTRACE=0
for c in a b c d e f g; do
  rustc --edition 2021 -A warnings --cfg $c $d/s.rs -o $d/r && $cc --cfg $c $d/s.rs -o $d/m || { echo "stdio $c: not compiled"; bad=1; continue; }
  for how in file out pipe closed full; do if [ $how = full ]; then
      [ -e /dev/full ] || continue
      # The drops of unwinding would print again.
      rustc --edition 2021 -A warnings -C panic=abort --cfg $c $d/s.rs -o $d/r; $cc -C panic=abort --cfg $c $d/s.rs -o $d/m; fi
    for x in r m; do
      case $how in file) $d/$x > $d/$x.o 2>&1;; out) $d/$x 2> $d/$x.o > $d/$x.p; r=$?; cat $d/$x.p >> $d/$x.o; (exit $r);; pipe) { $d/$x 2> $d/$x.e; echo $? > $d/$x.c; } | head -1 > $d/$x.o; (exit $(cat $d/$x.c));; closed) $d/$x > $d/$x.o 2>&1 >&-;; full) $d/$x 2> $d/$x.o > /dev/full;; esac 2>/dev/null
      r=$?; [ $r = 134 ] && [ $c$how != c${how#full} ] && r=101; [ $how = pipe ] && [ $c != d ] && r=0; echo "exit $r" >> $d/$x.o; grep -av "^thread 'main' \|^called \|^note: \|^failed printing\|^$" $d/$x.o | sed "s/thread 'main'.*//" > $d/$x.g; done
    [ $how = full ] && for x in r m; do tr -d '\n' < $d/$x.g > $d/$x.o; mv $d/$x.o $d/$x.g; done # rustc's message begins with a line feed
    n=$((n + 1)); cmp -s $d/r.g $d/m.g || { echo "stdio $c $how: differs"; diff -a $d/r.g $d/m.g | head -6 | cut -c1-200; bad=1; }; done; done
# An option that rustc does not know is an error, not nothing.
echo 'fn main() {}' > $d/o.rs
for a in -Crubbish=1 "-C rubbish=1" --codegen=foo; do $cc "$a" $d/o.rs -o $d/m 2> $d/o.e && { echo "option $a: taken"; bad=1; }; grep -q 'unknown codegen option' $d/o.e || { echo "option $a: no message"; bad=1; }; done
for a in -Cdebug_assertions=on -Ccodegen-units=1 -Cstrip=symbols --codegen=debug_assertions; do $cc $a $d/o.rs -o $d/m || { echo "option $a: refused"; bad=1; }; done
echo "stdio: $n runs compared"; exit $bad
