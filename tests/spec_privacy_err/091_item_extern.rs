// E0603: a private fn of an `extern` block
mod a { extern "C" { fn abs(x: i32) -> i32; } pub fn g() -> i32 { unsafe { abs(1) } } }
fn main() {
    a::g();
    unsafe { a::abs(1); } //~
}
