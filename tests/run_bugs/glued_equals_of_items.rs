// The same behind the parameters of types and associated types.
struct Q<T: Into<Option<u8>>=Option<u8>, U=u8>(T, U);
trait Lend { type X<'a, T: Clone>: Clone where Self: 'a, T: 'a; fn lend<'a>(&'a self, t: &'a u8) -> Self::X<'a, u8>; }
impl Lend for String { type X<'a, T: Clone>=(&'a str, &'a T) where T: 'a; fn lend<'a>(&'a self, t: &'a u8) -> (&'a str, &'a u8) { (self, t) } }
type Pair<'a, T: Into<Option<u8>>>=(&'a T, u8);
fn long(x: &String, y: &u8) -> usize { let l = x.lend(y); l.0.len() + *l.1 as usize }
fn pair<'a>(x: &'a Option<u8>) -> Pair<'a, Option<u8>> { (x, 1) }
struct W<const N: usize, T: From<[u8; 2]>=Vec<u8>>(T);
impl<T: Into<Option<u8>>> Q<T> { const Z: Option<Option<u8>>=None; fn z(self) -> Option<u8> { self.0.into() } }
fn main() {
    let q: Q = Q(Some(1), 2);
    let w: W<2> = W([1u8, 2].into());
    println!("{} {:?} {:?} {:?} {}", long(&"abc".to_string(), &4), pair(&None), q.z(), <Q>::Z, w.0.len());
}
