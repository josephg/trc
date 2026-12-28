// `len` of slices and arrays when traits have one too, for the slice, for references to it, by value or not.
mod a {
    pub trait ByRef { fn len(&self) -> usize; }
    impl ByRef for [u8] { fn len(&self) -> usize { 100 } }
    impl ByRef for str { fn len(&self) -> usize { 101 } }
    impl ByRef for [u8; 2] { fn len(&self) -> usize { 102 } }
    pub fn f(s: &[u8], t: &str, r: [u8; 2], n: &&[u8]) { println!("{} {} {} {}", s.len(), t.len(), r.len(), n.len()); }
}
mod b {
    pub trait ByVal { fn len(self) -> usize; }
    impl ByVal for &[u8] { fn len(self) -> usize { 200 } }
    impl ByVal for &mut [u8] { fn len(self) -> usize { 201 } }
    impl ByVal for &&[u8] { fn len(self) -> usize { 202 } }
    impl ByVal for &mut str { fn len(self) -> usize { 203 } }
    pub fn f(s: &[u8], m: &mut [u8], n: &&[u8]) { println!("{} {} {}", s.len(), n.len(), m.len()); }
    pub fn g(m: &mut [u8], t: &mut str) { println!("{} {} {}", (&*m).len(), (&mut *m).len(), t.len()); println!("{}", m[1..].len()); }
}
mod c {
    pub trait ByMut { fn len(&mut self) -> usize; }
    impl ByMut for [u8] { fn len(&mut self) -> usize { 300 } }
    impl ByMut for [u8; 2] { fn len(&mut self) -> usize { 301 } }
    pub fn f(m: &mut [u8], mut r: [u8; 2]) { println!("{} {}", m.len(), r.len()); r[0] = 1; }
}
fn gen<T: ExactSizeIterator>(t: T, s: &[T], m: &mut [T]) { println!("{} {} {}", t.len(), s.len(), m.len()); }
struct S<'a> { s: &'a [u16], m: &'a mut [u16] }
fn main() {
    a::f(&[1, 2, 3], "abcd", [0; 2], &&[1u8][..]);
    let mut v = [1u8, 2, 3];
    b::f(&[1, 2, 3], &mut v, &&[1u8, 2][..]);
    let mut c = [b'x'; 4];
    b::g(&mut v, std::str::from_utf8_mut(&mut c).unwrap());
    c::f(&mut v, [0; 2]);
    gen([1, 2, 3].iter(), &[[1].iter()], &mut [[1].iter(), [2].iter()]);
    let mut w = [5u16; 6];
    let s = S { s: &[1, 2], m: &mut w };
    println!("{} {} {} {}", s.s.len(), s.m.len(), s.m[2..].len(), "héllo".len());
    let q = &mut &mut [1u8, 2, 3][..];
    println!("{} {}", q.len(), (&&&[1u8, 2][..]).len());
}
