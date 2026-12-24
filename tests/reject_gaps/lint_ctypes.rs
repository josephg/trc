#![deny(improper_ctypes)]
#[allow(dead_code)]
struct Pair { x: i32, y: i32 }
extern "C" { fn take(p: *const Pair); }
fn main() {
    if std::hint::black_box(false) { unsafe { take(&Pair { x: 1, y: 2 }); } }
}
