// Each adapter asks several times for what the one within it gives; that must not be found out anew each time.
struct Iter<I>(I);
impl<I: Iterator> Iterator for Iter<I> { type Item = I::Item; fn next(&mut self) -> Option<I::Item> { self.0.next() } }
fn main() {
    let c = Iter(0i32..10).map(|x| x).map(|x| x).map(|x| x).map(|x| x).map(|x| x).map(|x| x).map(|x| x).map(|x| x).map(|x| x).map(|x| x).map(|x| x).map(|x| x).count();
    println!("{c}");
    let v: Vec<_> = (0..10).map(|x| x + 1).filter(|x| x % 2 == 0).map(|x| x * 3).enumerate().map(|(i, x)| i as i32 + x).filter(|x| *x > 6).map(|x| x - 1)
        .zip(0..).map(|(a, b)| a * b).skip(1).map(|x| (x, x)).filter_map(|(a, b)| if a > 0 { Some(b) } else { None }).map(|x| format!("<{x}>")).take(3).collect();
    println!("{v:?}");
    let l = ["a b", "c", "d e f"];
    let n = l.iter().flat_map(|s| s.split(' ')).map(|s| s.chars()).flatten().map(|c| c as u32).map(|c| c - 96).filter(|c| *c > 1).map(|c| c * 2).map(|c| c + 1).map(Some).flatten().inspect(|_| ()).fold(0, |a, b| a * 3 + b);
    println!("{n}");
}
