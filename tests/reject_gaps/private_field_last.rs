// Private fields in a struct literal are told only if there is nothing else.
mod m { pub struct S { a: u32 } }
fn main() {
    let _ = m::S { a: 1 };
    let _: u8 = "text"; //~ ERROR
}
