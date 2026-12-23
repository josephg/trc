// NonZero of 128 bits: 0 is `None`, and only if both halves are.
use std::num::{NonZero, NonZeroI128, NonZeroU128};
struct Loud(u8);
impl Drop for Loud { fn drop(&mut self) { println!("drop {}", self.0); } }
#[derive(Clone, Debug)]
enum E { A(NonZeroU128, String), B, C }
fn give<T>(x: T) -> T { std::hint::black_box(x) }
fn kind<T>(x: &Option<T>) -> &'static str { match x { Some(_) => "some", None => "none" } }
const K: Option<NonZeroU128> = NonZeroU128::new(1 << 64);
const N: Option<NonZeroU128> = NonZeroU128::new(0);
static T: [Option<NonZeroI128>; 3] = [NonZeroI128::new(-1), None, NonZeroI128::new(i128::MIN)];
fn main() {
    println!("{} {} {}", size_of::<Option<NonZeroU128>>(), size_of::<Option<Option<NonZeroI128>>>(), size_of::<Option<(NonZeroU128, Loud)>>());
    for x in [0, 1, 1 << 63, 1 << 64, 1 << 127, u128::MAX, 5 << 64] {
        let o = NonZero::new(give(x));
        println!("{x:x} {o:?} {} {} {}", o.is_some(), kind(&o), match o { None => 0, Some(n) => n.get() >> 60 });
        if let Some(n) = o { println!("{} {} {}", n.leading_zeros(), n.trailing_zeros(), Some(n) == o); }
        let i = give(NonZeroI128::new(x as i128));
        println!("{i:?} {}", i.map_or(7, |i| i.get().signum()));
        let l = give(o.map(|n| (n, Loud(n.trailing_zeros() as u8))));
        println!("{}", kind(&l));
        drop(l);
        let v = vec![o; 3];
        println!("{}", v.iter().flatten().count());
        let e = give(match o { Some(n) => E::A(n, format!("s{}", n.trailing_zeros())), None if x == 0 => E::B, None => E::C });
        println!("{:?}", e.clone());
    }
    println!("{K:?} {N:?} {T:?} {:?}", give(Some(K)));
    const { assert!(K.is_some() && N.is_none()) };
    let mut o = give(K); println!("{:?} {o:?}", o.take()); o = NonZeroU128::new(3 << 64); println!("{:?}", o.replace(NonZeroU128::MIN)); println!("{o:?}");
}
