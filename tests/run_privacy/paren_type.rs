struct A; struct S(pub (A), pub (u32, u8), pub(crate) u8, (u8, u8)); mod t { pub(super) struct A; pub struct T(pub (crate::A)); }
fn main() { let s = S(A, (1, 2), 3, (1, 1)); let _a = s.1.0; let t = t::T(A); let _b = &t.0; let _c = t::A; }
