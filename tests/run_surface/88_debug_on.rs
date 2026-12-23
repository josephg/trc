// flags: -O -C debug-assertions=on
// The macros as values, in constants and with a macro of the same name in the program.
#[allow(unused_macros)] macro_rules! assert_eq { ($($t:tt)*) => { compile_error!("not this one") } }
const fn half(n: u32) -> u32 { debug_assert!(n % 2 == 0, "odd"); n / 2 }
const H: u32 = half(8);
fn check(x: &str) { debug_assert_ne!(x, "") }
fn main() {
    let unit = debug_assert!(H == 4);
    let v = vec![1, 2];
    debug_assert_eq!(v, [1, 2], "{:?}", v);
    match v.len() { 2 => debug_assert_eq!(v.len(), 2), _ => debug_assert!(false) }
    check("a");
    println!("{unit:?} {}", cfg!(debug_assertions));
}
