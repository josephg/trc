// The program says itself how it starts, so with `--test` too nobody calls its tests.
#![no_main]
static CALLS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
#[no_mangle]
extern "C" fn main(argc: i32, _argv: *const *const u8) -> i32 {
    let before = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    println!("a main of its own: {argc} {before}");
    3
}
#[test]
fn is_not_called() {
    panic!("the harness ran");
}
