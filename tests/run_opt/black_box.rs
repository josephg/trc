// `black_box`: what goes in comes out, for all kinds of values, also in constants; and nothing is known of it.
use std::hint::black_box as b;

#[derive(Debug, Clone, PartialEq)]
struct Big { a: [u32; 9], s: String }
struct Say(u8);
impl Drop for Say { fn drop(&mut self) { println!("drop {}", self.0); } }

const C: u32 = b(3) + b(4);
static S: [u8; 2] = b([5, 6]);

#[inline(never)]
fn sum(v: &[u32]) -> u32 { let mut n = 0; for x in b(v) { n += b(*x); } n }
/// Something else may have changed what a `&mut` that was given away points to.
#[inline(never)]
fn again() -> u32 { let mut x = 1; let p = &mut x; *b(&mut *p) += 1; let y = *p; *b(&mut *p) += 1; y * 10 + *p }
#[inline(never)]
fn turns(n: u32) -> u32 { let mut x = 0; for _ in 0..b(n) { x = b(x) + b(1); } x }

fn main() {
    assert_eq!((C, S), (7, [5, 6]));
    println!("{} {} {}", sum(&[1, 2, 3]), again(), turns(1000));
    println!("{:?} {:?} {:?} {:?}", b(1u8), b(-1i128), b(1.5f64), b(0.25f32));
    println!("{:?} {:?} {:?} {:?}", b('x'), b(()), b((1u8, 2u64)), b(Some(3u16)));
    let big = Big { a: [7; 9], s: "seven".into() };
    assert_eq!(b(big.clone()), big);
    assert_eq!(b(&big).s.len(), 5);
    println!("{}", b("text")); println!("{:?}", b(&[1u8, 2][..])); println!("{}", b(Box::new(4)));
    let say = b(Say(1)); b(Say(2)); println!("then"); drop(b(say));
    let f = b(|x: u32| x + 1); println!("{}", f(b(1))); println!("{}", b(turns as fn(u32) -> u32)(5));
    let mut v = vec![1, 2]; b(&mut v).push(3); println!("{v:?} {}", b(v.as_ptr()) == v.as_ptr());
    let d: &dyn Fn() -> u32 = b(&|| 9); println!("{}", d());
    if b(true) && !b(false) { println!("end"); }
}
