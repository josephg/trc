struct K { b: [u8; Self::MAX], u: usize } impl K { const MAX: usize = 4; } impl From<[u8; Self::MAX]> for K { fn from(b: [u8; Self::MAX]) -> Self { Self { b, u: Self::MAX } } }
fn main() { let k = K::from([1; 4]); println!("{} {}", k.b[0], k.u); }
