// How a number becomes one of the type that is needed.
struct S {
    a: u8,
}
fn f(_: u8) {}
fn main() {
    let (a, b, c) = (1u8, 2u32, 3usize);
    f(2u32);
    f(b);
    f(b + 1);
    f(-1i8);
    f(c);
    f(1.0f32);
    let _: u32 = a;
    let _: usize = b;
    let _: f64 = b;
    let _: i64 = a + 1;
    let _ = a == b;
    let _ = b == a;
    let _ = a < 3u16;
    let _: u8 = if true { 1 } else { b };
    let a = 2u32;
    let _ = S { a };
    let _ = S { a: a };
}
