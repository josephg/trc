#[path = "z.rs"] mod z;
pub fn y() -> i32 { mod w { pub(super) fn n() -> i32 { super::z::Z } } w::n() }
