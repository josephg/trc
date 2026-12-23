// Guards with `let` behind alternatives of which a value may match several: each is tried.
#[derive(Debug, Clone)] struct D(u32); impl Drop for D { fn drop(&mut self) { print!("d{} ", self.0); } }
fn get(n: u32) -> Option<D> { (n > 2).then(|| D(n)) }
fn f(p: (u32, u32), q: Option<(u32, D)>) -> u32 {
    let r = match (p, &q) {
        ((x, _) | (_, x), _) if let Some(d) = get(x) => { let c = || d.0 + x; c() }
        ((x @ (1 | 0), y) | (y, x), Some((z, _))) if let (true, Some(D(k @ 5..))) = (x < 2, &get(y + z)) => k * 100 + x,
        _ => 0,
    };
    r + match q { None => 1, Some((n, d) ) if let (3 | 4, _) = (n, 1) => d.0 + 10, Some((_, d)) => d.0 }
}
fn g(v: &[u32]) -> u32 { let mut t = 0; for x in v { t += match (x, x) { (2 | 3, y) | (y, 4..=6) if let 3..=5 = *y + 1 => 'a: { if *y == 2 { break 'a 7; } *y } (_, _) if let Some(z) = Some(9) => z, _ => unreachable!() }; } t }
fn main() {
    println!("{}", f((1, 9), None)); println!("{}", f((9, 1), None)); println!("{}", f((1, 1), Some((3, D(8))))); println!("{}", f((1, 2), Some((3, D(8))))); println!("{}", f((2, 0), Some((7, D(8))))); println!("{}", g(&[1, 2, 3, 4, 5, 6, 7]));
}
