// Constants that may have no value, next to branches that are never taken: nothing here mentions one that has none.
use std::cell::Cell;
use std::fmt::{self, Debug, Display};
use std::mem::{forget, size_of};

thread_local! { static DROPS: Cell<u32> = const { Cell::new(0) }; }
thread_local! { static NAMES: std::cell::RefCell<Vec<String>> = std::cell::RefCell::new(vec![]); }

struct Fail<T>(T);
impl<T> Fail<T> {
    const C: () = panic!();
    fn use_it(&self) { Self::C }
}
struct Small<T>(T);
impl<T> Small<T> {
    const OK: () = assert!(size_of::<T>() < 5);
    const FNS: [fn() -> usize; 2] = [size_of::<T>, || size_of::<T>() * 2];
    fn get(self) -> T { Self::OK; self.0 }
}
struct Loud<T: Debug>(T);
impl<T: Debug> Loud<T> { const HALF: usize = 8 / size_of::<T>(); }
impl<T: Debug> Drop for Loud<T> { fn drop(&mut self) { DROPS.set(DROPS.get() + Self::HALF as u32); } }
impl<T: Debug> Display for Loud<T> { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "loud {:?} {}", self.0, Self::HALF) } }

struct Down<const N: usize>;
impl<const N: usize> Down<N> { const NEXT: usize = N - 1; }
fn below<const N: usize>() -> usize { if N == 0 { 0 } else { more::<N>() } }
fn more<const N: usize>() -> usize { N }

trait Named { const N: i32; const PART: i32 = 100 / Self::N; fn part(&self) -> i32 { Self::PART } fn sized(&self) where Self: Sized { Fail(0u8).use_it() } }
impl Named for u8 { const N: i32 = 5; }
impl Named for u16 { const N: i32 = 0; const PART: i32 = -1; }

fn dead<T: Debug + Clone>(x: T) -> usize {
    if false {
        let v = Fail(x.clone());
        forget(v);
        let l = vec![Loud(x.clone()), Loud(x.clone())];
        for i in l.iter() { println!("{i}"); }
        let b: Box<dyn Display> = Box::new(Loud(x.clone()));
        println!("{b}");
        return Small(1u8).get() as usize;
    }
    while false { let _x = Loud(x.clone()); }
    let l = Loud(x);
    if false { drop(l); 1 } else { size_of::<T>() }
}
fn rec<T>(n: u32) -> u32 { if n == 0 { if false { rec::<T>(1) } else { 7 } } else { rec::<T>(n - 1) + 1 } }

fn main() {
    println!("{} {}", dead(1u8), dead(3u32));
    println!("drops {}", DROPS.get());
    println!("{} {}", Small(3u8).get(), Small('x').get());
    println!("{:?}", Small::<u16>::FNS.map(|f| f()));
    println!("{} {} {}", below::<0>(), below::<3>(), Down::<4>::NEXT);
    println!("{} {}", 7u8.part(), 7u16.part());
    let named: [&dyn Named2; 2] = [&1u8, &1u16];
    println!("{}", named.iter().map(|n| n.two()).sum::<i32>());
    println!("{}", rec::<u8>(4));
    if false { let l = [Loud(1u8), Loud(2)]; println!("{}", l[0]); let _f = || println!("{}", Loud(1u16)); }
    NAMES.with(|n| { n.borrow_mut().push("a name".into()); println!("{:?}", n.borrow()); });
    println!("{}", Loud(5u16));
    println!("drops {}", DROPS.get());
}
trait Named2 { fn two(&self) -> i32; }
impl<T: Named> Named2 for T { fn two(&self) -> i32 { self.part() * 2 } }
