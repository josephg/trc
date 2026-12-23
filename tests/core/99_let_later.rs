// A pattern without a value may name the fields of structs.
#[repr(C)] #[derive(Debug)] struct A { x: u8, y: u32 }
struct T(u8, String);
struct G<X> { a: X, b: Vec<X> }
struct D(u8); impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
struct H { d: D, e: D }
macro_rules! off { ($Ty:path, $f:ident) => {{ #[allow(unused)] let $Ty { $f: _, .. }; std::mem::offset_of!($Ty, $f) }}; }
fn b(s: &str) -> usize { off!(crate::A, y) + s.len() }
fn main() {
    println!("{}", b("ab"));
    let A { x, y: z }; x = 3; z = x as u32 + 1; println!("{x} {z}");
    let T(a, mut s); a = 1u8; s = String::from("s"); s.push('t'); println!("{a} {s}");
    let G { a, b: (b) }; b = vec![1u16, 2]; a = b[1]; println!("{a} {b:?}");
    let (H { d, .. }, n); d = D(1); let e; e = D(2); n = 5; println!("{n} {}", d.0 + e.0);
    let H { e: _, d: _ };
}
