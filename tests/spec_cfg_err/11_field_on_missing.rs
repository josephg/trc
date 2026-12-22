// E0063: a field that is on, missing in a literal
struct S { a: i32, #[cfg(not(off))] b: i32 }
fn main() {
    let s = S { a: 1 }; //~
    let _x = s.a;
}
