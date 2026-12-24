// What looks as if it must fail, but does not, or rustc does not know it.
use std::mem::size_of;
#[allow(clippy::no_effect)]
fn guarded(give: bool) -> i32 {
    let none = 0;
    if none != 0 { return 1 / none; }
    let mut count = 0u8;
    while count < 3 { count += 1; }
    let index = 5;
    let list = vec![1, 2, 3, 4, 5, 6];
    let mut last = 255u8;
    if give { last = 1; }
    let next = last.wrapping_add(1);
    list[index] + count as i32 + next as i32
}
fn sizes<T>() -> usize {
    let size = size_of::<T>();
    if size == 0 { 0 } else { 100 / size }
}
fn caught(f: impl Fn() -> i32 + std::panic::UnwindSafe) -> bool { std::panic::catch_unwind(f).is_err() }
#[allow(unconditional_panic, arithmetic_overflow)]
fn allowed() -> i32 {
    let none = 0;
    1 / none
}
async fn later() -> i32 {
    let none = 0;
    1 / none
}
struct Cells { a: [i32; 2] }
fn casts() -> (u8, u16, usize) {
    // What comes later says what the literals are.
    let x = 7;
    let p = &x as *const u8;
    let y: u8 = x;
    let list = [1, 2, 3];
    let s = &list as &[u16];
    let first: u16 = list[2];
    let cells = Cells { a: [1, 2] };
    let q = &cells.a as *const i32;
    assert_eq!(unsafe { *p + *q as u8 }, y + 1);
    (y, first, s.len())
}
fn floats(x: f64) -> &'static str {
    const TOP: f64 = 1.0;
    match x { -0.0..=TOP => "within", -2.0..=2.0 => "near", _ => "far" }
}
fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    println!("{} {}", guarded(true), guarded(false));
    println!("{} {}", sizes::<()>(), sizes::<u64>());
    println!("{}", caught(allowed));
    drop(later());
    println!("{:?}", casts());
    println!("{} {} {}", floats(0.5), floats(-1.0), floats(3.0));
}
