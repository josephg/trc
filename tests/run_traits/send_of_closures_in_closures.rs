// Whether what is behind `impl Iterator` is `Send`, where a closure that takes `&u32` lies within what another one gives: tantivy.
fn need<T: Send>(t: T) -> T { t }
fn a() -> impl Iterator<Item = u32> { (0..3).flat_map(|x| (0..x).filter(|d| *d < 2)) }
fn b(m: u32) -> impl Iterator<Item = u32> { (0..3).flat_map(move |x| (0..x).map(move |y| y + x).take_while(move |d| *d < m)) }
fn c(m: u32) -> impl Iterator<Item = u32> { (0..3).flat_map(move |x| Some(x).into_iter().filter(move |_| m > 1)) }
struct Bits(Vec<[u8; 8]>, u32);
impl Bits { fn all(&self) -> impl Iterator<Item = u32> + '_ { self.0.iter().enumerate().flat_map(move |(n, l)| l.iter().map(move |b| *b as u32 + n as u32).take_while(move |v| *v < self.1)) } }
fn boxed(b: &Bits) -> Box<dyn Iterator<Item = u32> + Send + '_> { Box::new(b.all()) }
fn main() {
    println!("{:?} {:?} {:?}", need(a()).collect::<Vec<_>>(), need(b(3)).collect::<Vec<_>>(), need(c(4)).collect::<Vec<_>>());
    println!("{:?}", boxed(&Bits(vec![[1, 2, 3, 4, 5, 6, 7, 8], [0; 8]], 5)).collect::<Vec<_>>());
}
