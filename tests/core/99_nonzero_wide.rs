// `None` of a number with 16 bytes that is not zero is zero: both halves count.
use std::num::{NonZeroI128, NonZeroU128};
use std::mem::size_of;
const H: u128 = 1 << 64;
const MIN: NonZeroI128 = NonZeroI128::new(i128::MIN).unwrap();
const NO: Option<NonZeroU128> = NonZeroU128::new(0);
static L: [Option<NonZeroU128>; 4] = [NonZeroU128::new(H), None, NonZeroU128::new(1), NonZeroU128::new(H + 1)];
struct D(&'static str); impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
enum E { A(NonZeroU128, D), B }
struct P { a: u8, n: Option<NonZeroI128>, b: u8 }
#[inline(never)] fn some(n: Option<NonZeroU128>) -> &'static str { match n { Some(x) if x.get() == H => "high", Some(_) => "some", None => "none" } }
#[inline(never)] fn eat<T>(o: Option<T>) -> bool { o.is_some() }
#[inline(never)] fn mk(n: u128) -> Option<NonZeroU128> { NonZeroU128::new(n) }
fn main() {
    println!("{} {} {}", size_of::<Option<NonZeroU128>>(), size_of::<Option<Option<NonZeroI128>>>(), size_of::<Option<u128>>());
    println!("{MIN} {NO:?}");
    for x in &L { println!("{} {} {:?}", some(*x), eat(*x), x.map(|x| x.get() >> 64)); }
    for i in [0, 1, H, H << 63, u128::MAX] { let n = mk(i); println!("{} {} {}", some(n), eat(n), if let Some(n) = n { n.leading_zeros() } else { 999 }); }
    for i in [0, H] { let e = match mk(i) { Some(n) => E::A(n, D("a")), None => E::B }; if let E::A(n, _) = &e { println!("{n}"); } }
    let mut p = P { a: 1, n: None, b: 2 }; println!("{:?} {} {}", p.n, p.a, p.b); p.n = NonZeroI128::new(-(1 << 64)); println!("{:?} {} {}", p.n, p.a, p.b); p.n = None; println!("{}", p.n.is_none());
    println!("{:?} {}", Some(mk(H)), Some(mk(0)) == Some(None)); println!("{}", unsafe { std::mem::transmute::<_, u128>(mk(0)) });
}
