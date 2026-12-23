// `Filter::count` asks how many there may be.
struct L(usize, Option<usize>);
impl Iterator for L {
    type Item = usize;
    fn next(&mut self) -> Option<usize> { if self.0 == 0 { None } else { self.0 -= 1; Some(self.0) } }
    fn size_hint(&self) -> (usize, Option<usize>) { print!("hint "); (0, self.1) }
}
fn main() {
    println!("{}", L(10, Some(20)).filter(|x| x % 3 == 0).count());
    println!("{}", L(10, None).filter(|x| *x > 3).count());
    println!("{}", (0..100).filter(|x| x % 7 == 0).count());
}
