struct S { a: u8 }
fn main() { let s = S { a: 1 }; let p = &raw const s; let _ = std::ptr::addr_of!((*p).a); }
