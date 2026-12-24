// What the borrow checker has to accept.
struct P { a: String, v: Vec<String> }
struct D { s: String }
impl Drop for D { fn drop(&mut self) {} }
static S: String = String::new();
fn yes<T>(_: &T) -> bool { false }
fn main() {
struct T<A, B>(A, B); struct N { a: u8, b: String } impl<A, B> T<A, B> { fn f(self, a: &mut A, b: &mut B) { Self(*a, *b) = self } } let (mut a, mut b) = (1, 2); T(3, 4).f(&mut a, &mut b); let mut s; let q; N { a: q, b: s } = N { a: 1, b: String::new() }; s.push('a'); let l; (l, N { b: s, .. }) = (1, N { a: 1, b: String::new() }); T(a, _) = T(5, 1); id2(&l); fn id2(_: &i32) {} match 0 { ref mut z if { let p = z as *const i32; p.is_null() } => {} ref mut z if { let r = z as &i32; *r == 3 } => { let m = z as *mut i32; id2(z); } _ => {} } drop(q);
println!("done");
}
