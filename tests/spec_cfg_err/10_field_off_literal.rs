// E0560: a field that is off, in a literal
struct S { a: i32, #[cfg(off)] b: i32 }
fn main() {
    let s = S { a: 1, b: 2 }; //~
    let _x = s.a;
}
