// What a bound says of the closure that another one gives back is not what it says of that other one.
fn hook<F, G>(f: F) where F: Fn(&u8) -> G + 'static, G: FnOnce() -> usize + 'static { println!("{}", f(&3)()) }
trait Say: for<'a> FnMut(&'a str) {}
impl<F: for<'a> FnMut(&'a str)> Say for F {}
fn say<F: Say>(mut f: F) { f("x"); f(&"yz".to_string()) }
fn cut() -> impl Fn(&str) -> &str { |x: &str| -> &str { &x[1..] } }
fn main() {
    hook(|x| { let y = *x as usize; move || y + 1 });
    let mut n = 0;
    say(|s| n += s.len());
    println!("{n} {}", cut()("abc"));
}
