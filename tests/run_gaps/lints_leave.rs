// `return` and calls that never come back, in places where nothing behind them is lost.
#![deny(unreachable_code)]
#[derive(Debug)]
struct Pair { a: u8, b: u8 }
fn leave(code: u8) -> ! { panic!("{code}") }
fn pick(n: u8) -> Option<Pair> {
    let a = match n { 0 => return None, 1 => 10, 2 => (20), _ => leave(n) };
    let b = if n > 1 { a } else { return Some(Pair { a, b: 0 }) };
    let c = (if b > 100 { return None } else { b }, match b { 99 => leave(b), x => x });
    let Some(d) = c.0.checked_add(1) else { return None };
    let e = [d, Some(c.1).unwrap_or_else(|| leave(1))];
    Some(Pair { a: e[0], b: if e[1] == 77 { leave(e[1]) } else { e[1] } })
}
fn sum(l: &[u8]) -> u8 {
    let mut r = 0;
    for x in l { r += match x { 0 => continue, 9 => break, x => (*x, 1).0 }; }
    return r;
}
fn main() {
    println!("{:?} {:?} {:?}", pick(0), pick(1), pick(2));
    println!("{}", sum(&[1, 0, 5, 9, 7]));
    let f = |x: u8| -> u8 { if x == 0 { return 1; } x };
    println!("{} {}", f(0), f(4));
    if f(1) == 1 { return }
}
