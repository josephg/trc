trait T { unsafe extern "C" fn f(&self, _: ...) {} }
impl T for u8 {}
fn main() { let _x: &dyn T = &1u8; }
