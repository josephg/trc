struct S;
impl S { fn ä(&self) {} }
#[no_mangle] static ÜBER: u8 = 1; //~ ERROR
fn main() { S.ä() }
