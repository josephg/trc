// A slice has some methods only if its elements are arrays, bytes or strings: for others a trait may have such a name.
#[derive(Debug, Clone, PartialEq)]
struct Bytes<const N: usize>([u8; N]);
trait Flat {
    fn as_flattened(&self) -> Vec<u8>;
    fn as_flattened_mut(&mut self) -> &mut u8;
    fn is_ascii(&self) -> &'static str;
    fn to_ascii_uppercase(&self) -> u8 { 9 }
}
impl<const N: usize> Flat for [Bytes<N>] {
    fn as_flattened(&self) -> Vec<u8> { self.iter().flat_map(|b| b.0).collect() }
    fn as_flattened_mut(&mut self) -> &mut u8 { &mut self[0].0[0] }
    fn is_ascii(&self) -> &'static str { "mine" }
}
struct Word([u8; 2]);
impl Flat for [Word] {
    fn as_flattened(&self) -> Vec<u8> { self.iter().map(|w| Bytes(w.0)).collect::<Vec<_>>().as_flattened() }
    fn as_flattened_mut(&mut self) -> &mut u8 { &mut self[0].0[1] }
    fn is_ascii(&self) -> &'static str { "word" }
}
trait Joined { fn join(&self, by: u8) -> String; fn concat(&self) -> usize; }
impl Joined for [Word] {
    fn join(&self, by: u8) -> String { format!("{}{by}", self.len()) }
    fn concat(&self) -> usize { self.len() }
}
fn main() {
    let mut x = [Bytes([1, 2]), Bytes([3, 4])];
    *x.as_flattened_mut() = 7;
    let y: &mut [Bytes<2>] = &mut x;
    *y.as_flattened_mut() += 1;
    println!("{:?} {} {}", y.as_flattened(), y.is_ascii(), x.to_ascii_uppercase());
    let w = vec![Word([5, 6]), Word([7, 8])];
    println!("{:?} {} {} {}", w.as_flattened(), w[..].is_ascii(), w.join(3), w.concat());
    // These have their own.
    let mut a = [[1, 2], [3, 4]];
    a.as_flattened_mut()[3] = 5;
    println!("{:?} {} {:?}", a.as_flattened(), b"ab".is_ascii(), ["a", "b"].join("-") + &["c", "d"].concat());
}
