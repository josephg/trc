// flags: -C strip=symbols
// Without a table of names, which is what a program gets if nobody asks for one, a backtrace has its frames still, but no names. (With `-C panic=abort` rustc has no tables to walk the stack by on macOS, unless there is `-g`; ours always has. So this asks tools/realtests.sh for unwinding, by the word catch_unwind.)
use std::{backtrace::{Backtrace, BacktraceStatus}, hint::black_box};
#[inline(never)]
fn inner(n: u32) -> Backtrace { if n == 0 { black_box(Backtrace::force_capture()) } else { black_box(inner(n - 1)) } }
fn main() {
    let trace = inner(2);
    let text = trace.to_string();
    // There is no way to walk the stack in wasm.
    let wasm = cfg!(target_family = "wasm");
    println!("{}", wasm || trace.status() == BacktraceStatus::Captured);
    let frames = text.lines().filter(|l| l.trim_start().split_once(": ").is_some_and(|x| x.0.parse::<u32>().is_ok())).count();
    println!("{} {}", wasm || frames >= 4, text.contains("inner"));
}
