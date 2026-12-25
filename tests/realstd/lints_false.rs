// What looks unused, unreachable or misnamed and is not.
#![deny(warnings)]
use std::marker::PhantomData;
use std::sync::atomic::Ordering;

enum Void {}
enum State { Start, Middle(u8), End }
impl State {
    fn next(self) -> State {
        use self::State::*;
        match self { Start => Middle(1), Middle(1) => Middle(2), Middle(_) => End, End => Start }
    }
}
struct Typed<T> { n: u32, marker: PhantomData<T> }
macro_rules! getters { ($t:ident { $($f:ident: $e:expr),* }) => { impl $t { $(fn $f(&self) -> u32 { $e })* } } }
struct Two;
getters!(Two { one: 1, two: 2 });
macro_rules! tuple { ($($T:ident)*) => { #[allow(non_snake_case)] fn sum(($($T,)*): (u8, u8, u8)) -> u8 { 0 $(+ $T)* } } }
tuple!(A B C);
#[cfg(feature = "none")]
#[macro_export]
macro_rules! missing { () => {}; }
#[cfg(feature = "none")]
#[allow(unused)]
impl<T> Clone for Typed<T> where T: Copy { fn clone(&self) -> Self { nothing::at_all() } }
fn unwrap(x: Result<u8, Void>) -> u8 { match x { Ok(v) => v, Err(void) => match void {} } }
fn name(o: Ordering) -> &'static str {
    match o { Ordering::Relaxed => "relaxed", Ordering::Acquire | Ordering::Release => "one", Ordering::AcqRel | Ordering::SeqCst => "both", _ => unreachable!() }
}
fn last(x: Option<u8>) -> u8 {
    if x.is_none() { return late(); }
    return x.unwrap();
    fn late() -> u8 { 9 }
}
fn pair() -> (u64, u64) { (3, 4) }

fn main() {
    let (mut lo, mut hi);
    (lo, hi) = pair();
    lo += 1; hi += lo;
    let mut state = State::Start;
    let mut n = 0;
    while !matches!(state, State::End) { state = state.next(); n += 1; }
    let mut held = Some(5);
    match held { Some(ref mut x) => *x += 1, None => {} }
    let t = Typed::<u8> { n: 7, marker: PhantomData };
    let kind = |_: ()| -> Result<State, State> { Err(State::End) };
    println!("{lo} {hi} {n} {held:?} {} {} {} {}", t.n, Two.one() + Two.two(), sum((1, 2, 3)), unwrap(Ok(4)));
    println!("{} {} {} {}", name(Ordering::SeqCst), last(None), last(Some(2)), matches!(kind(()), Err(State::End)));
    // These are to be deprecated in a version that is not known yet.
    println!("{:?} {:?}", std::char::from_u32(65), std::char::from_digit(4, 10));
}
