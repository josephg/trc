#[inline(never)] fn touch(a: &mut [u64; 12], x: u64) { for (i, v) in a.iter_mut().enumerate() { *v += x + i as u64; } }
#[inline(never)] fn two(c: bool) -> [u64; 12] {
    let mut a = [1; 12]; let mut b = [2; 12];
    touch(&mut a, 10); touch(&mut b, 100);
    if c { return a; }
    b
}
#[inline(never)] fn late(c: u64) -> [u64; 12] {
    let mut a = [1; 12];
    touch(&mut a, 10);
    let mut b = [2; 12];
    touch(&mut b, a[3]);
    if c == a[2] { return b; }
    a
}
struct Show<'a>(&'a [u64; 12]);
impl Drop for Show<'_> { fn drop(&mut self) { println!("{:?}", self.0); } }
#[inline(never)] fn early(c: u64) -> [u64; 12] {
    let mut a = [1; 12];
    touch(&mut a, 10);
    { let s = Show(&a); if s.0[2] == c { return [7; 12]; } }
    a
}
#[inline(never)] fn result(c: u64) -> Result<[u64; 12], u64> {
    let mut a = [1; 12];
    touch(&mut a, 10);
    { let s = Show(&a); if s.0[2] == c { return Err(c); } }
    Ok(a)
}
fn main() {
    println!("{:?}\n{:?}", two(true), two(false));
    println!("{:?}\n{:?}", late(13), late(1));
    println!("{:?}\n{:?}", early(13), early(1));
    println!("{:?}\n{:?}", result(13), result(1));
}
