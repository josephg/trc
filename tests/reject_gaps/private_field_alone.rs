mod m { pub struct S { a: u32 } }
fn main() {
    let _ = m::S { a: 1 }; //~ ERROR
}
