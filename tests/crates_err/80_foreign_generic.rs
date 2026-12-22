// E0044
//@ a.rs
extern "C" { pub fn foo<'a>(x: &'a u8);
    fn bar<T>(); //~
}
//@ main.rs: a
fn main() {}
