// The place of an expression in parentheses begins with these.
fn sub(x: u32) -> u32 { 10 / (x - 5) }
fn two(x: u32) -> u32 { ((x - 5)) }
fn index(v: &[u32]) -> u32 { 1 + (v[9]) }
fn nested(v: &[usize]) -> usize { v[(v[(v[0])])] }
fn closure(x: u32) -> u32 {
    let f = |a: u32| (a - 9);
    (f(x))
}
#[track_caller]
fn told() -> u32 { panic!("t") }
fn call() -> u32 { 1 + (told()) }
fn negated(x: i32) -> i32 { (-x) }
fn generic<T: Copy + Into<u64>>(x: T) -> u64 { std::cmp::max::<u64>(1, (x.into() - 9)) }
fn compared(x: u32) -> bool { 3 > (x - 7) }
fn main() {
    if cfg!(target_family = "wasm") { return; }
    std::panic::set_hook(Box::new(|p| println!("{}", p.location().unwrap())));
    let zero = std::hint::black_box(0u32);
    let calls: [&(dyn Fn() -> bool + std::panic::RefUnwindSafe); 10] = [
        &|| sub(zero) == 1,
        &|| two(zero) == 1,
        &|| index(&[]) == 1,
        &|| nested(&[1, 7]) == 1,
        &|| closure(zero) == 1,
        &|| call() == 1,
        &|| negated(i32::MIN + zero as i32) == 1,
        &|| generic(zero) == 1,
        &|| compared(zero),
        &|| { let mut a = 3u8; (a -= 9 + zero as u8); a == 1 },
    ];
    for f in calls {
        println!("{}", std::panic::catch_unwind(f).is_err());
    }
}
