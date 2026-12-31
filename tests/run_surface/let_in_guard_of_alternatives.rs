// edition: 2024
// `a | b if let ..`: the guard runs for each alternative that fits, and the body with what that one has bound.
#![allow(irrefutable_let_patterns)]
use std::cell::Cell;
struct Loud<'a>(&'a str, &'a Cell<u32>);
impl Drop for Loud<'_> {
    fn drop(&mut self) {
        self.1.set(self.1.get() + 1);
        println!("  drop {}", self.0);
    }
}
fn even<'a>(n: u32, drops: &'a Cell<u32>) -> Option<(u32, Loud<'a>)> {
    println!("  asked {n}");
    let loud = Loud(if n % 2 == 0 { "even" } else { "odd" }, drops);
    (n % 2 == 0).then_some((n / 2, loud))
}
fn first(p: (u32, u32, String), drops: &Cell<u32>) -> String {
    match p {
        (x, _, s) | (_, x, s) if let Some((half, loud)) = even(x, drops) && half != 5 => {
            let f = |k: u32| match (k, half) { (a, _) | (_, a) if a > 2 => a, _ => 0 };
            println!("  body {x} {half} {} {}", loud.0, f(1));
            s + "!"
        }
        (.., s) if s.is_empty() => return "empty".into(),
        (a, ..) => a.to_string(),
    }
}
fn moved(b: Box<u32>, t: (u8, u8)) -> u32 {
    match t {
        (1, _) | (_, 2) if let y = b => *y,
        _ => 0,
    }
}
fn inner(v: &[(Option<u32>, Option<u32>)]) -> Vec<u32> {
    let mut out = vec![];
    'all: for p in v {
        let n = match *p {
            (Some(n), _) | (_, Some(n)) if let 3.. = n => {
                let mut sum = 0;
                for i in 0..n {
                    match (i, n) {
                        (a, _) | (_, a) if let Some(b) = a.checked_sub(4) => sum += b,
                        _ if i == 7 => continue 'all,
                        _ => sum += 100,
                    }
                }
                sum
            }
            (None, None) => break,
            _ => 1,
        };
        out.push(n)
    }
    out
}
fn main() {
    let drops = Cell::new(0);
    for (a, b, s) in [(4, 6, "x"), (3, 6, "y"), (10, 8, "z"), (3, 5, ""), (3, 7, "w")] {
        println!("{a} {b}");
        println!("{} {}", first((a, b, s.to_string()), &drops), drops.get());
    }
    println!("{} {} {}", moved(Box::new(7), (1, 2)), moved(Box::new(8), (0, 2)), moved(Box::new(9), (0, 0)));
    println!("{:?}", inner(&[(Some(1), Some(5)), (Some(3), None), (Some(2), Some(1)), (Some(9), None), (None, None), (Some(3), None)]));
}
