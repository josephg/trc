// A closure in a tuple takes the types of its parameters from the bounds on a type that is not known yet: that of an `impl Fn` in the result, or a parameter of the fn that is called.
fn pair() -> (u8, impl Fn(&str) -> usize) { (1u8, |y| y.len()) }
fn first() -> (impl Fn(&str) -> &str, u8) { (|y| y.trim(), 2) }
fn returned(n: usize) -> (u8, impl Fn(&str) -> bool) { return (3u8, move |y| y.len() > n); }
fn deep() -> (u8, (impl Fn(&[u8]) -> u8, impl Fn((u8, char)) -> String)) { (1, (|l| l[0] + 1, |(a, b)| format!("{a}{b}"))) }
fn three() -> (u8, impl Iterator<Item = u8>, impl Fn(&str) -> usize) { (1, std::iter::once(5), |y| y.len()) }
fn call<F: Fn(&str) -> usize>(x: (u8, F)) -> usize { x.1("four") + x.0 as usize }
fn len(x: &str) -> usize { x.len() }
fn main() {
    println!("{} {} {}", pair().1("ab"), first().0(" x "), returned(1).1("ab"));
    println!("{} {}", (deep().1 .0)(&[7]), (deep().1 .1)((4, 'z')));
    let (a, mut b, c) = three();
    println!("{a} {:?} {}", b.next(), c("xyz"));
    println!("{} {}", call((3, |y| y.len())), call((3, len)));
}
