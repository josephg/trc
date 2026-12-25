// What is lent of a constant, of a call that rustc promotes, and in a `super let` is there for as long as it is asked for.
use std::pin::pin;
struct Pair<T>(T);
impl<T: 'static> Pair<T> {
    const PAIR: (u8, (Option<T>, [Option<T>; 2])) = (1, (None, [None, None]));
    const TWO: [Option<T>; 2] = [None, None];
    fn in_brackets() -> &'static Option<T> { &(Self::PAIR.1).0 }
    fn with_arguments() -> &'static Option<T> { &Pair::<T>::TWO[1] }
    fn of_a_type() -> &'static Option<T> { &<Pair<T>>::TWO[0] }
}
trait Me: Sized { fn me(&self) -> &Self { self } }
impl Me for usize {}
// A constant whose name does not look like one, and a variable whose name does.
struct Odd<T>(T);
#[allow(non_upper_case_globals)]
impl<T: 'static> Odd<T> { const pair: (u8, [Option<T>; 2]) = (1, [None, None]); fn part() -> &'static Option<T> { &(Self::pair.1)[1] } }
#[allow(non_snake_case)]
fn variable(PAIR: (u8, String)) -> usize { let x = &(PAIR.1); x.len() }
fn size() -> &'static usize { std::mem::size_of::<u64>().me() }
fn minus() -> &'static f64 { let ref x = -1.5; x }
fn sum() -> &'static i32 { let ref x = -(1 + 2); x }
fn deep<T: Copy>(o: &mut Option<&&&T>, v: &'static &'static &'static T) { *o = Some(v); }
struct Lent<'a>(&'a i32);
impl Drop for Lent<'_> { fn drop(&mut self) { println!("drop {}", self.0); } }
fn same<T>(x: T) -> T { x }
fn see<T>(_: &T, n: i32) -> i32 { n }
// Nobody gives a value to the array of `&mut []`: it comes into being there, and is not there before in the loop.
struct Answer<'h, 'b> { heads: &'h mut [&'b str], word: Option<&'b str> }
impl<'h, 'b> Answer<'h, 'b> { fn new(heads: &'h mut [&'b str]) -> Self { Answer { heads, word: None } } }
fn read<'h, 'b>(a: &mut Answer<'h, 'b>, b: &'b str, heads: &'h mut [&'b str]) -> Result<usize, ()> { heads[0] = b; a.heads = heads; a.word = Some(b); Ok(b.len()) }
fn answers(text: &mut String) -> Result<usize, ()> {
    loop {
        let n = {
            let mut heads = [""; 3];
            let mut a = Answer::new(&mut []);
            match read(&mut a, text.as_str(), &mut heads) { Ok(n) => n + a.heads.len() + a.word.map_or(0, str::len), Err(e) => return Err(e) }
        };
        text.push('x');
        if n > 12 { return Ok(n); }
    }
}
fn main() {
    println!("{:?} {:?} {:?}", Pair::<u8>::in_brackets(), Pair::<String>::with_arguments(), Pair::<String>::of_a_type());
    println!("{} {} {}", size(), minus(), sum());
    println!("{:?} {}", Odd::<String>::part(), variable((1, "abc".to_string())));
    let mut o = None;
    deep(&mut o, &&&4u8);
    println!("{}", o.unwrap());
    println!("{}", see(&*pin!(Lent(same(&same(3)))), 5));
    println!("{:?}", answers(&mut "ab".to_string()));
}
