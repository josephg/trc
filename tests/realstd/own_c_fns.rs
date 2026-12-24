// A program may have fns that the library, too, has for others or only declares: then all call that of the program, also code that was compiled before.
use std::ffi::CStr;
#[unsafe(no_mangle)]
pub extern "C" fn strlen(p: *const u8) -> usize {
    let mut n = 0;
    while unsafe { *p.add(n) } != 0 && n < 3 {
        n += 1;
    }
    n
}
#[unsafe(no_mangle)]
pub extern "C" fn getpid() -> i32 {
    7
}
#[unsafe(no_mangle)]
pub extern "C" fn sched_yield() -> i32 {
    println!("yield");
    0
}
fn main() {
    unsafe extern "C" {
        fn strlen(p: *const u8) -> usize;
        fn abs(x: i32) -> i32;
    }
    println!("{} {}", unsafe { strlen(c"ab".as_ptr().cast()) }, unsafe { abs(-4) });
    println!("{:?}", unsafe { CStr::from_ptr(std::hint::black_box(c"ab".as_ptr())) });
    #[cfg(unix)]
    {
        println!("{}", std::process::id());
        std::thread::yield_now();
    }
}
