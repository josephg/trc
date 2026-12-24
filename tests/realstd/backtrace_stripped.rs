// flags: -g -C strip=debuginfo -C split-debuginfo=off
// The names stay, the lines go. (On macOS rustc would else leave them in a file next to the program.)
// With `-C panic=abort` ours has no tables to walk the stack by; this word asks tools/realtests.sh for the other way: catch_unwind.
fn inner() -> String { std::backtrace::Backtrace::force_capture().to_string() }
fn main() {
    if cfg!(target_family = "wasm") { return; }
    let text = inner();
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    for (i, l) in lines.iter().enumerate() {
        if l.contains("backtrace_stripped::") {
            println!("{} {}", l.split_once(": ").unwrap().1, lines.get(i + 1).is_some_and(|l| l.starts_with("at ")));
        }
    }
}
