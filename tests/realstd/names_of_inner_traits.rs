// Names that also traits of crates have that std has for itself (gimli, object, memchr, hashbrown): a program sees only its own traits.
trait Reader { fn read_u8(&mut self) -> Option<u8>; fn offset_from(&self, base: &Self) -> usize; }
impl Reader for &[u8] {
    fn read_u8(&mut self) -> Option<u8> { let (a, b) = self.split_first()?; *self = b; Some(*a) }
    fn offset_from(&self, base: &Self) -> usize { base.len() - self.len() }
}
struct Counter(u32);
impl Counter {
    fn wrapping_mul(&self, n: u32) -> u32 { self.0 * n + 1 }
    fn len(self) -> usize { self.0 as usize }
}
trait Splat { fn splat(n: u8) -> Self; fn movemask(self) -> u32; }
impl Splat for [u8; 4] {
    fn splat(n: u8) -> Self { [n; 4] }
    fn movemask(self) -> u32 { self.iter().enumerate().map(|(i, x)| ((x >> 7) as u32) << i).sum() }
}
mod own_len {
    pub trait Len { fn len(self) -> &'static str; }
    impl Len for [u16; 2] { fn len(self) -> &'static str { "by value" } }
}
fn by_trait() -> &'static str { use own_len::Len; [1u16, 2].len() }
fn generic<R: Reader + Copy>(mut r: R) -> (u32, usize) {
    let start = r;
    let mut sum = 0;
    while let Some(b) = r.read_u8() { sum = b as u32 + sum * 3; }
    (sum, r.offset_from(&start))
}

fn main() {
    println!("{:?}", generic(&[1u8, 2, 3][..]));
    let c = Counter(5);
    println!("{} {} {}", c.wrapping_mul(3), 7u32.wrapping_mul(u32::MAX), c.len());
    println!("{} {}", [1, 2, 3].len(), [[0u8; 3]; 2].len());
    println!("{}", by_trait());
    println!("{:b} {}", <[u8; 4]>::splat(200).movemask(), [1u8, 255, 0, 128].movemask());
    let p: *const u8 = &3;
    println!("{} {}", p.is_null(), vec![1, 2].len().wrapping_add(usize::MAX));
}
