// Variables whose type is known only after the `let`: what closures capture of them, and the arms that give them their value. Found by laterfuzz.
struct D(u8);
impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
#[derive(Clone, Copy)] struct U;
struct G { us: [U; 3], n: D, w: [u8; 2] }
struct B<T>(T);
struct Str(&'static str);
impl<T> std::ops::Deref for B<T> { type Target = T; fn deref(&self) -> &T { println!("b"); &self.0 } }
impl std::ops::Deref for Str { type Target = str; fn deref(&self) -> &str { println!("s"); self.0 } }
fn g() -> G { G { us: [U; 3], n: D(3), w: [1, 2] } }
fn arms(n: u8, a: &B<Str>, c: &str) {
    let x; x = match n { 0 => a, 2 => { let _d; _d = D(1); a } 3 => { if a.0.0.len() == 1 { return; } a } _ => c };
    let y; y = match n { 0 => { let _d = D(2); a } 1 => match n { 1 => { let _d = D(4); a } _ => c } _ => c };
    println!("{} {}", x.len(), y.len());
}
fn main() {
    { let s; s = (1, (7u64, D(5))); let c = move || { let i = || { &s.1; 1 }; i() }; println!("{}", c()); println!("e"); }
    { let s; s = (1, Box::new((7u64, D(6)))); let c = move || { let i = || s.1.0; i() }; println!("{}", c()); println!("e"); }
    { let mut t = (7u64, D(7)); let s; s = (1, &mut t); let mut c = || { let mut i = || { s.1.0 += 1; s.1.0 }; i() }; println!("{}", c()); println!("e"); }
    { let s; s = (1, [(2, D(8)), (3, D(9))]); let c = move || { let i = || s.1[1].0; i() }; println!("{}", c()); println!("e"); }
    // The element has no size, and lies where the field with a `drop` does.
    { let s; s = g(); let c = move || { let _x; _x = s.us[0]; 1 }; println!("{}", c()); drop(c); println!("e"); }
    { let s = g(); let c = move || { let _x; _x = (s.us[1], s.w[1]); 2 }; println!("{}", c()); drop(c); println!("e"); }
    for n in 0..5 { arms(n, &B(Str("ab")), "cde"); }
}
