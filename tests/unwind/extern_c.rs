// flags: -C panic=unwind
// A panic may not get out of an `extern "C"` fn, also not to a catch further up.
extern "C" fn f(n: i32) -> i32 { 10 / n }
fn main() { println!("{}", f(5)); println!("{:?}", std::panic::catch_unwind(|| f(0)).is_err()); }
