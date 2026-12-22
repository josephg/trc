// E0609: a field that is off
struct S { a: i32, #[cfg(off)] b: i32 }
fn main() {
    let s = S { a: 1 };
    let _x = s.a;
    let _x = s.b; //~
}
