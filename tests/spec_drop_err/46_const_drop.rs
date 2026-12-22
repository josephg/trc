// E0493: a value would drop while a constant is computed
struct D(i64);
impl Drop for D {
    fn drop(&mut self) {}
}
const N: i64 = (D(5), 6).1;
extern "C" {
    fn exit(code: i32) -> !;
}
fn main() {
    unsafe { exit(N as i32) }
}
