// edition: 2024
// Differences of pointers within a constant.
#[repr(C)] struct S { a: u32, b: u32 }
const A: isize = { let s = S { a: 1, b: 2 }; let p = &s.a as *const u32; let q = &s.b as *const u32; unsafe { q.offset_from(p) } };
const B: usize = { let s = [1u8, 2, 3]; let r = s.as_ptr_range(); unsafe { r.end.offset_from_unsigned(r.start) } };
fn main() { println!("{} {}", A, B); }
