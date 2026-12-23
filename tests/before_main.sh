#!/bin/bash
# tests/before_main.sh COMPILER : what std does before `main`, as rustc's: a stack that overflows says so and aborts, any other bad address is the plain
# signal, and files 0 to 2 are open, so that no file of the program's own gets what it prints.
set -u; CC=$1; T=$(mktemp -d); trap 'rm -rf "$T"' EXIT; bad=0; ulimit -t 20 -c 0; ulimit -s 8192
made() { "$CC" $o --edition 2021 -A warnings "$T/p.rs" -o "$T/p" || { echo "FAIL $1 $o: not compiled"; bad=1; }; }
# ended CODE NAME LINES : the exit code, and how many of its lines on stderr are those of an overflow
ended() {
    { "$T/p" > "$T/out" 2> "$T/err"; c=$?; } 2> /dev/null
    n=$(sed "s/^thread 'main' ([0-9]*) has/thread 'main' has/" "$T/err" | grep -cE "^(thread 'main' has overflowed its stack|fatal runtime error: stack overflow, aborting)$")
    [ $c = "$1" ] && [ "$n" = "$3" ] || { echo "FAIL $2 $o: exit $c, want $1; $(head -3 "$T/err")"; bad=1; }
}
for o in "-C panic=unwind" "-C panic=abort" "-O"; do
    # In 256 and in 300,000 bytes a call.
    for n in 32 37500; do
        echo "use std::hint::black_box; fn f(n: u64) -> u64 { let a = black_box([n; $n]); if black_box(n) == u64::MAX { 0 } else { f(n + 1) + a[(n % 32) as usize] } } fn main() { println!(\"{}\", f(0)); }" > "$T/p.rs"; made "deep $n"; ended 134 "deep $n" 2
    done
    echo 'fn main() { unsafe { (std::hint::black_box(4096usize) as *mut u8).write_volatile(1); } }' > "$T/p.rs"; made address; ended 139 address 0
    echo 'extern "C" { fn open(p: *const u8, how: i32, ...) -> i32; } fn main() { let n = unsafe { open(b"/dev/null\0".as_ptr(), 0) }; std::process::exit(n) }' > "$T/p.rs"; made closed
    "$T/p" <&- >&- 2>&-; c=$?; [ $c = 3 ] || { echo "FAIL closed $o: the next file is $c, want 3"; bad=1; }
done
# A test runs in a process that is forked; rustc's ends all of them.
echo 'fn f(n: u64) -> u64 { let a = std::hint::black_box([n; 32]); if n == u64::MAX { 0 } else { f(n + 1) + a[(n % 32) as usize] } } #[test] fn deep() { f(0); }' > "$T/p.rs"; o=--test; made test
"$T/p" 2>&1 | grep -qE "^thread 'deep' .*has overflowed its stack$" || { echo "FAIL $o"; bad=1; }
[ $bad = 0 ] && echo "before main: ok"; exit $bad
