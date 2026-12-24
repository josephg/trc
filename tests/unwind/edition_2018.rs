// Before edition 2021 `panic!(value)` panics with the value itself.
// edition: 2018
fn number() { panic!(123); }
fn text(s: &'static str) { panic!(s) }
fn string() { panic!(String::from("a {}")) }
fn list(n: usize) { if n > 1 { panic!(vec![1u8, 2, 3],) } }
fn kind(f: impl FnOnce() + std::panic::UnwindSafe) -> String {
    let e = match std::panic::catch_unwind(f) { Ok(()) => return "none".to_string(), Err(e) => e };
    if let Some(n) = e.downcast_ref::<i32>() { return format!("i32 {}", n); }
    if let Some(s) = e.downcast_ref::<&'static str>() { return format!("str {}", s); }
    if let Some(s) = e.downcast_ref::<String>() { return format!("String {}", s); }
    if let Some(v) = e.downcast_ref::<Vec<u8>>() { return format!("Vec {:?}", v); }
    "other".to_string()
}
fn main() {
    println!("{} {} {} {} {}", kind(number), kind(|| text("b {}")), kind(string), kind(|| list(2)), kind(|| list(1)));
}
