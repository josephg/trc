// Closures in closures that use what lies in a box that is a part of a variable: that part is moved, and dropped once.
#[inline(never)] fn junk(n: u64) -> u64 { let a = std::hint::black_box([n; 60]); a[7] }
fn call<A, R>(a: A, f: impl FnOnce(A) -> R) -> R { f(a) }
fn mv<T>(t: T) -> T { junk(3); std::hint::black_box(t) }
struct D(u64); impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
struct In { x: u8, w: [u64; 3], s: String, d: D } struct S { a: u8, i: In, t: (u16, In), b: Box<In> }
fn inn(n: u64) -> In { In { x: n as u8, w: [n, n + 1, n + 2], s: format!("s{n}"), d: D(n) } }
fn new(n: u64) -> S { S { a: 1, i: inn(n), t: (2, inn(n + 100)), b: Box::new(inn(n + 200)) } }
fn main() {
    { let s = new(10); let f = move || s.b.w[1]; println!("{}", f()); drop(f); println!("m"); }
    { let s = new(10); let f = || s.b.w[1]; println!("{}", f()); println!("m"); }
    { let s = new(10); let f = move || { let g = || s.b.w[1]; g() }; println!("{}", call((), |()| f())); println!("m"); }
    { let s = new(10); let f = move || { let g = || { let h = || s.b.w[1]; h() }; g() }; println!("{}", mv(f)()); println!("m"); }
    { let s = new(10); let f = move || { let g = || { let h = || s.b.d.0; h() }; g() }; println!("{}", mv(f)()); println!("m"); }
    { let s = new(10); let f = || { let g = move || s.b.s.len(); g() }; println!("{}", mv(f)()); println!("m"); }
    { let s = new(10); let f = || { let g = || { let t = s.b; t.x }; g() }; println!("{}", mv(f)()); println!("m"); }
    { let s = new(10); let f = || { let g = || { let t = s.b.s; t }; g() }; println!("{}", mv(f)()); println!("m"); }
    { let s = new(10); let f = move || { let g = || { let t = s.b.d; println!("t"); }; g() }; mv(f)(); println!("m"); }
    { let mut s = new(10); let mut f = || { let mut g = || { s.b.w[0] += 1; s.b.w[0] }; g() }; println!("{}", f()); println!("{}", s.b.w[0]); }
    { let mut s = new(10); let mut f = move || { let mut g = || { s.b.w[0] += 1; s.b.w[0] }; g() + g() }; println!("{}", mv(f)()); println!("m"); }
    { let s: (u8, Box<[u64]>) = (1, Box::new([5, 6, 7])); let f = move |i: usize| { let g = || s.1[i]; g() }; println!("{}", call(1, mv(f))); }
    { let s: (D, Box<[u64]>) = (D(1), Box::new([5, 6, 7])); let f = move |i: usize| { let g = || { let h = || s.1[i]; h() }; g() }; println!("{}", call(1, mv(f))); }
    { let s: (D, Box<Box<(u8, u64)>>) = (D(1), Box::new(Box::new((5, 6)))); let f = move || { let g = || { let h = || s.1.1; h() }; g() }; println!("{}", mv(f)()); println!("m"); }
    { let s: (D, Box<(D, Box<(D, u64)>)>) = (D(1), Box::new((D(2), Box::new((D(3), 6))))); let f = move || { let g = || { let h = || s.1.1.1; h() }; g() }; println!("{}", mv(f)()); println!("m"); }
    { let s = new(10); let p = &s; let f = move || { let g = || { let h = || p.b.w[1]; h() }; g() }; println!("{}", mv(f)()); println!("m"); }
    { let mut s = new(10); { let p = &mut s; let mut f = move || { let mut g = || { let mut h = || { p.b.w[1] += 1; p.b.w[1] }; h() }; g() }; println!("{}", mv(f)()); } println!("m"); }
    { let s = new(10); let v = vec![1u64]; let f: Box<dyn FnOnce() -> u64> = Box::new(move || { let g = || { let h = || s.b.w[1] + v[0]; h() }; g() }); println!("{}", mv(f)()); println!("m"); }
    { let s = (D(4), Box::new((D(5), D(6)))); let f = || { let g = || { drop(s.1.0); }; g() }; mv(f)(); println!("m"); }
    { let s = (D(4), Box::new((D(5), D(6)))); let f = move || { let g = move || { let h = || s.1.1.0; h() }; mv(g)() }; println!("{}", mv(f)()); println!("m"); }
    { let s = (D(4), Box::new((D(5), D(6)))); let f = move |x: bool| { if x { let g = move || { let h = || s.1.1.0; h() }; mv(g)() } else { 1 } }; println!("{}", mv(f)(false)); println!("m"); }
}
