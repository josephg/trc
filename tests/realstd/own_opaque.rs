// A fn that needs to know what its own `impl Trait` is, and constants that ask for it before all signatures are read.
use std::ops::Deref;

fn count_down(n: u8) -> Option<impl Iterator<Item = u8>> {
    if n > 3 {
        let _ = count_down(n - 1);
    }
    Some((0..n).rev())
}

struct Holder<T>(T);
impl Holder<u32> {
    fn twice(&self) -> u32 { self.0 * 2 }
}
fn held(again: bool) -> Holder<impl Sized> {
    if again {
        println!("{}", held(false).twice());
    }
    Holder(21u32)
}

fn called(again: bool) -> impl Deref<Target = impl Fn() -> u8> {
    if again {
        println!("{}", called(false)());
    }
    Box::new(|| 5u8)
}

trait Answers {
    fn answer(again: bool) -> impl Sized {
        if again {
            let known: u32 = Self::answer(false);
            println!("{known}");
        }
        42u32
    }
}
impl Answers for () {}

trait Sizes: Copy { const SIZE: usize; }
impl Sizes for u8 { const SIZE: usize = 32; }
const fn small() -> impl Sizes { 0u8 }
const fn size_of_it<T: Sizes>(_: T) -> usize { T::SIZE }
const fn size_of_result<T>(_: fn() -> T) -> usize { std::mem::size_of::<T>() }
fn short() -> impl Sized { 0u16 }
#[repr(usize)]
enum Numbered { First = size_of_it(small()), Second }
struct Sized_ { by_value: [u8; size_of_it(small())], by_result: [u8; size_of_result(short)] }

// Two inherent methods of one name, of which the bounds allow one.
trait Big {}
impl Big for i64 {}
impl<T: Big> Holder<T> {
    fn which(&self) -> &str { "big" }
}
impl Holder<i32> {
    fn which(&self) -> &str { "i32" }
}

fn main() {
    println!("{:?}", count_down(5).unwrap().collect::<Vec<_>>());
    held(true);
    called(true);
    <()>::answer(true);
    println!("{} {} {}", Numbered::First as usize, Numbered::Second as usize, std::mem::size_of::<Sized_>());
    println!("{} {}", Holder(1i64).which(), Holder(1i32).which());
}
