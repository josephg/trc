// Before edition 2021 a closure captures all of each variable that is in it. The edition is that of the closure, also in a macro of another crate.
//@ new.rs:
#[macro_export] macro_rules! get { ($p:expr) => { move || $p.a.0 } }
//@ old.rs: new; --edition 2018
#[macro_export] macro_rules! get_old { ($p:expr) => { move || $p.a.0 } }
pub struct D(pub i32); impl Drop for D { fn drop(&mut self) { print!("{} ", self.0); } }
pub struct P { pub a: D, pub b: D, pub n: i32 }
pub fn mk(n: i32) -> P { P { a: D(n), b: D(n + 1), n } }
fn size<T>(t: &T) -> usize { std::mem::size_of_val(t) / std::mem::size_of::<usize>() }
fn twice(mut f: impl FnMut() -> i32) -> i32 { f() + f() }
pub fn all() {
    { let p = mk(1); let f = move || p.a.0; print!("{} | ", f()); drop(f); println!("moved"); }
    { let p = mk(1); { let f = || { let _a = p.a; }; f(); print!("| "); } println!("part"); }
    { let p = mk(1); { let f = || drop(p.b); print!("{} | ", std::mem::size_of_val(&f)); } println!("not called"); }
    { let p = mk(1); { let f = move || { let _ = &p.n; }; f(); } println!("copy"); }
    { let p = mk(1); { let f = move || { let _ = p; }; f(); } println!("wild"); }
    { let (p, q) = (mk(1), mk(3)); { let f = move || { let _ = p; q.b.0 }; print!("{} ", f()); } println!("wild first"); }
    { let p = mk(1); { let f = || { let _ = p; }; f(); print!("{} ", size(&f)); } println!("wild by reference"); }
    { let mut p = mk(1); let n = twice(|| { p.n += 1; p.n }); println!("{} {} changed", n, p.n); }
    { let mut p = mk(1); let r = &mut p; let f = || r.n += r.a.0; print!("{} ", size(&f)); { let mut f = f; f(); } println!("{}", p.n); }
    { let t = (1i32, String::from("x"), [mk(5), mk(7)]); let f = move || t.0 + t.2[1].n; print!("{} {} ", f(), size(&f)); drop(f); println!("tuple"); }
    { let b = Box::new(mk(1)); { let f = move || b.a.0; print!("{} {} ", f(), size(&f)); } println!("box"); }
    { let b = Box::new((D(1), D(2))); { let f = || { let _x = b.1; print!("in "); }; f(); } println!("out of a box"); }
    { let p = mk(1); { let f = move || { let g = || p.a.0; g() }; print!("{} ", f()); } println!("nested"); }
    { let p = mk(1); let r = &p; let f = move || r.b.0; print!("{} {} ", f(), size(&f)); drop(f); println!("reference"); }
    { let p = mk(1); let f = async move { p.a.0 }; drop(f); println!("future"); }
    { let p = mk(1); let f = new::get!(p); print!("{} ", f()); drop(f); println!("macro of 2021"); }
}
//@ main.rs: new old
use old::{mk, D};
fn main() {
    old::all();
    { let p = mk(1); let f = old::get_old!(p); print!("{} ", f()); drop(f); println!("macro of 2018"); }
    { let p = mk(1); let f = move || p.a.0; print!("{} ", f()); drop(f); println!("2021"); }
    let _ = D(9);
}
//@ expected
1 | 1 2 moved
1 2 | part
12 | 1 2 not called
1 2 copy
1 2 wild
4 3 4 1 2 wild first
1 wild by reference
1 2 5 3 changed
1 2 1 2
1 2 8 7 5 6 7 8 tuple
1 1 1 2 box
in 2 1 out of a box
1 1 2 nested
2 1 reference
1 2 1 2 future
1 macro of 2021
1 2 1 1 2 macro of 2018
1 2021
1 2 9 