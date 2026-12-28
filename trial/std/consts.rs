// Constants: of every class, in fns with parameters, behind references that live for ever, computed, by thread, from a library.
use std::cell::{Cell, RefCell};
use std::fmt::Debug;
use std::mem::size_of;
#[inline(never)] fn hide<T>(x: T) -> T { std::hint::black_box(x) }
trait Kind { const NAME: &'static str; const BYTES: usize; const LIST: [u16; 3]; const PAIR: (u8, &'static [i32]) = (7, &[1, 2, 3]); const MAKE: fn(i32) -> i32; const NONE: Option<String> = None; const BIG: u128; type Of: Copy + Debug + 'static; const OF: Self::Of; }
struct A; struct B; struct C<T>(T);
fn twice(x: i32) -> i32 { x * 2 } fn less(x: i32) -> i32 { x - 1 }
impl Kind for A { const NAME: &'static str = "a"; const BYTES: usize = 3; const LIST: [u16; 3] = [1, 2, 3]; const MAKE: fn(i32) -> i32 = twice; const BIG: u128 = 1 << 99; type Of = (u8, f64); const OF: (u8, f64) = (1, 2.5); }
impl Kind for B { const NAME: &'static str = "bee"; const BYTES: usize = 9; const LIST: [u16; 3] = [9; 3]; const PAIR: (u8, &'static [i32]) = (1, &[]); const MAKE: fn(i32) -> i32 = less; const BIG: u128 = 5; type Of = &'static str; const OF: &'static str = "of b"; }
impl<T: Kind> Kind for C<T> { const NAME: &'static str = T::NAME; const BYTES: usize = T::BYTES * 2 + 1; const LIST: [u16; 3] = [T::LIST[0], 0, T::LIST[2]]; const MAKE: fn(i32) -> i32 = T::MAKE; const BIG: u128 = T::BIG + 1; type Of = Option<T::Of>; const OF: Option<T::Of> = Some(T::OF); }
fn by_value<T: Kind>() -> (&'static str, usize, [u16; 3], (u8, &'static [i32]), i32, bool, u128) { (T::NAME, T::BYTES, T::LIST, T::PAIR, (T::MAKE)(10), T::NONE.is_none(), T::BIG) }
fn lent<T: Kind>() -> (&'static [usize], &'static [&'static str; 2], &'static u128, &'static usize, T::Of) { (&[T::BYTES, 1, T::BYTES], &[T::NAME, "x"], &T::BIG, &T::BYTES, T::OF) }
fn computed<T: Kind>() -> (&'static bool, &'static u8, &'static (u64, i64), &'static [u16; 5], &'static f32) { (&(3 < 4), &(200u8 as u8), &(1 << 9, -(6 * 7)), &[7; 5], &-1.5) }
fn open<T>() -> (&'static [Option<T>], &'static usize) where T: 'static { (&[None, None], &const { size_of::<T>() }) }
fn nested<T: Kind>() -> &'static &'static [&'static [usize]] { &(&[&[T::BYTES] as &[usize], &[], &[1, 2]] as &[&[usize]]) }
fn plain() -> (&'static i32, &'static [u64], &'static &'static str, &'static Option<&'static str>, &'static [(u8, &'static str); 2], &'static char) { (&LIMIT, &TABLE, &NAME, &Some(NAME), &[(1, NAME), (BYTE, "two")], &'x') }
const LIMIT: i32 = -40; const TABLE: [u64; 3] = [1, u64::MAX, 3]; const NAME: &str = "name"; const BYTE: u8 = b'q'; const BYTES: &[u8] = b"by\0tes"; const TWO: (&str, Option<&[u8]>) = ("t", Some(BYTES));
const FNS: [fn(i32) -> i32; 2] = [twice, less]; const UNIT: () = (); const ZERO: [u8; 0] = []; const F: f64 = -0.5; const WIDE: i128 = -(1 << 100);
fn uses(n: usize) -> (i32, u64, &'static str, usize, char, i32, f64, i128) { UNIT; let z = ZERO; (LIMIT + n as i32, TABLE[n], TWO.0, TWO.1.unwrap().len() + BYTES.len() + z.len(), NAME.chars().nth(n).unwrap(), FNS[n % 2](5), F * 2.0, WIDE / 3) }
const CELL: Cell<i32> = Cell::new(5); const LISTS: RefCell<Vec<i32>> = RefCell::new(Vec::new()); const EMPTY: Vec<String> = Vec::new();
fn cells() -> (i32, i32, usize, usize) { let c = CELL; c.set(6); let d = &CELL; d.set(7); let l = LISTS; l.borrow_mut().push(1); LISTS.borrow_mut().push(2); let mut v = EMPTY; v.push("s".into()); (c.get() + CELL.get(), d.get(), l.borrow().len(), v.len() + EMPTY.len()) }
struct Loud(u8); impl Drop for Loud { fn drop(&mut self) { println!("loud {}", self.0); } } const LOUD: Loud = Loud(3); const LOUDS: [Loud; 2] = [Loud(4), Loud(5)];
fn loud() -> u8 { let x = LOUD; let n = LOUDS[1].0; let _ = LOUD; let r = &LOUD; n + r.0 + x.0 }
static COUNT: Cell2 = Cell2(Cell::new(1)); struct Cell2(Cell<u32>); unsafe impl Sync for Cell2 {} static NAMES: [&str; 2] = ["p", NAME]; static mut RAW: [u8; 4] = [1; 4]; static HERE: &u32 = &BASE; static BASE: u32 = 77;
fn statics() -> (u32, &'static str, u8, u32, bool) { COUNT.0.set(COUNT.0.get() + 1); unsafe { RAW[1] += 5; } (COUNT.0.get(), NAMES[1], unsafe { RAW[1] }, *HERE, std::ptr::eq(HERE, &BASE)) }
thread_local! { static MINE: Cell<u32> = const { Cell::new(3) }; static OURS: RefCell<String> = RefCell::new("o".into()); }
fn threads() -> (u32, u32, String) { MINE.with(|m| m.set(m.get() + 1)); let other = std::thread::spawn(|| MINE.with(|m| { m.set(m.get() + 10); m.get() })).join().unwrap(); OURS.with(|o| o.borrow_mut().push('u')); (MINE.get(), other, OURS.with(|o| o.borrow().clone())) }
unsafe extern "C" { static environ: *const *const u8; }
fn outer() -> bool { unsafe { !environ.is_null() && !(*environ).is_null() } }
fn lengths<const N: usize, const C: char>() -> (&'static [u8; N], &'static usize, &'static char, [u8; N]) { (&[1; N], &N, &C, [2; N]) }
fn matched<T: Kind>(n: usize, s: &str) -> u8 { match n { 0 => 0, _ if n == T::BYTES => 1, 40..=LAST => 2, _ => match s { NAME => 3, "" => 4, _ => 5 } } } const LAST: usize = 50;
fn error(n: i32) -> Result<i32, &'static dyn Debug> { if n > 0 { Ok(n) } else { Err(&"small") } }
fn calls() -> (&'static usize, &'static std::ops::RangeInclusive<i32>, &'static u8) { (&size_of::<u64>(), &(1..=5), &u8::MAX) }
fn all<T: Kind>() { println!("{:?} {:?} {:?} {:?}", by_value::<T>(), lent::<T>(), computed::<T>(), nested::<T>()); println!("{} {} {}", matched::<T>(hide(9), "a"), matched::<T>(hide(45), "a"), matched::<T>(hide(60), "name")); }
enum Held { One(i32), Two(u8, i32), None }
fn absent() -> (i32, i32, i32) { (match Held::None { Held::One(ref x) => *x, Held::Two(_, ref x) => *x, Held::None => 7 }, match Held::Two(1, 2) { Held::One(ref x) => *x, Held::Two(_, ref x) => *x, Held::None => 7 }, match (Held::One(4), 5) { (Held::One(ref x), ref y) => *x + *y, _ => 0 }) }
fn main() {
    println!("{:?}", absent());
    all::<A>(); all::<B>(); all::<C<A>>(); all::<C<C<B>>>();
    println!("{:?} {:?} {}", open::<u8>(), open::<String>(), open::<[u64; 5]>().0.len()); println!("{:?} {:?}", plain(), calls());
    for n in 0..3 { println!("{:?}", uses(hide(n))); } println!("{:?} {}", cells(), loud()); println!("{:?} {:?}", statics(), statics()); println!("{:?} {}", threads(), outer());
    println!("{:?} {:?}", lengths::<3, 'c'>(), lengths::<0, 'd'>()); println!("{:?} {:?}", error(hide(1)).is_ok(), error(hide(-1)).err());
}
