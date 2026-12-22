// `const { }` that nothing reaches, `&mut` in constants where it is allowed.
extern "C" { fn putchar(c: i32) -> i32; }
fn f<T>() { return; const { panic!() } } fn g() { return; const { panic!() } } fn h() { let _c = || g(); }
static mut A: &mut i32 = &mut 4; const B: i32 = { let mut x = 3; let r = &mut x; *r += 1; *r };
static mut M: i32 = 3; const R: &i32 = unsafe { &*&raw const M }; const P: *const i32 = &raw const M;
fn main() { f::<i32>(); g(); h(); unsafe { *A += B; M += 1; putchar(48 + *A); putchar(48 + *R); putchar(48 + *P); } }
