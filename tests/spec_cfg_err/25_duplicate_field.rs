// E0124: two fields of one name, both on
struct S {
    #[cfg(all())] a: i32,
    #[cfg(not(off))] a: i32, //~
}
fn main() {}
