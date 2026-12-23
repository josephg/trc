#!/bin/bash
# tests/broken_pipe.sh COMPILER : what a program does whose output nobody reads any more: that is an error for who writes, not a signal. As with rustc,
# whose exit codes these are; also when the panic has a message with arguments, which nobody can read either.
set -u; CC=$1; T=$(mktemp -d); trap 'rm -rf "$T"' EXIT; bad=0; ulimit -t 20
# ended CODE NAME OPTIONS : the program in $T/p.rs, whose stdout and stderr go to a reader that takes one line
ended() {
    "$CC" $3 --edition 2021 "$T/p.rs" -o "$T/p" || { echo "FAIL $2: not compiled"; bad=1; return; }
    { ("$T/p" 2>&1; echo $? > "$T/code") | head -1 > /dev/null; } 2> /dev/null
    [ "$(cat "$T/code")" = "$1" ] || { echo "FAIL $2 $3: exit $(cat "$T/code"), want $1"; bad=1; }
}
for o in "-C panic=unwind" "-C panic=abort" "-O"; do
    p=101; [ "$o" != "-C panic=abort" ] || p=134
    echo 'fn main() { for i in 0..100000 { println!("line {i}"); } }' > "$T/p.rs"; ended $p stdout "$o"
    echo 'fn main() { for i in 0..100000 { eprintln!("line {i}"); } }' > "$T/p.rs"; ended $p stderr "$o"
    echo 'extern "C" { fn write(f: i32, p: *const u8, n: usize) -> isize; } fn main() { for _ in 0..100000 { if unsafe { write(1, b"abcdefg\n".as_ptr(), 8) } < 0 { std::process::exit(7); } } }' > "$T/p.rs"; ended 7 write "$o"
    echo 'extern "C" { fn write(f: i32, p: *const u8, n: usize) -> isize; } fn main() -> Result<(), i32> { while unsafe { write(1, b"abcdefg\n".as_ptr(), 8) } > 0 {} Err(5) }' > "$T/p.rs"; ended 1 result "$o"
done
echo 'fn main() { for i in 0..100000 { println!("line {i}"); } }' > "$T/p.rs"; "$CC" --edition 2021 "$T/p.rs" -o "$T/p"; "$T/p" 2> "$T/err" | head -1 > /dev/null
grep -q "^failed printing to stdout: Broken pipe (os error 32)$" "$T/err" || { echo "FAIL message: $(cat "$T/err")"; bad=1; }
[ $bad = 0 ] && echo "broken pipes: ok"; exit $bad
