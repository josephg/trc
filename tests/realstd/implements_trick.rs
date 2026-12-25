// An item of an inherent impl whose bounds do not hold for the type hides none of a trait: so programs ask whether a type has a trait.
use std::cell::Cell;
trait No { const YES: bool = false; fn n() -> u8 { 1 } fn m(&self) -> u8 { 3 } }
impl<T: ?Sized> No for T {}
macro_rules! implements {
    ($t:ty: !$tr:path) => { !implements!($t: $tr) };
    ($t:ty: $tr:path) => {{
        struct W<T: ?Sized>(std::marker::PhantomData<T>);
        #[allow(dead_code)] impl<T: ?Sized + $tr> W<T> { const YES: bool = true; }
        <W<$t>>::YES
    }};
}
struct W<T: ?Sized>(std::marker::PhantomData<T>);
impl<T: ?Sized + Copy> W<T> { const YES: bool = true; fn n() -> u8 { 2 } fn m(&self) -> u8 { 4 } }
struct Sz<T: ?Sized>(std::marker::PhantomData<T>);
impl<T> Sz<T> { const YES: bool = true; }
type A = W<String>;
const K: bool = A::YES;
fn general<T>() -> (bool, u8) { (W::<T>::YES, W::<T>::n()) }
fn copy<T: Copy>() -> (bool, u8) { (W::<T>::YES, W::<T>::n()) }
struct P<'a, T: ?Sized>(&'a mut T);
unsafe impl<T: ?Sized + Send> Send for P<'_, T> {}
struct Q<T>(*const T);
unsafe impl<T: Sync> Sync for Q<T> {}
fn main() {
    println!("{} {} {} {}", implements!(P<u32>: Send), implements!(P<Cell<u32>>: Send), implements!(Q<u32>: !Send), implements!(Q<u32>: Sync));
    println!("{} {} {}", implements!(Q<Cell<u32>>: !Sync), implements!(P<Q<u32>>: !Send), implements!(str: !Sized));
    println!("{} {} {}", implements!(String: Copy), implements!(u32: Copy), implements!(u16: From<u8>));
    const { assert!(!implements!(String: Copy)) };
    println!("{} {} {} {}", W::<String>::YES, W::<u8>::YES, W::<String>::n(), W::<u8>::n());
    println!("{} {} {}", W::<String>::m(&W(std::marker::PhantomData)), <W<u8>>::m(&W(std::marker::PhantomData)), W::<str>(std::marker::PhantomData).m());
    println!("{:?} {:?} {} {} {}", general::<u8>(), copy::<u8>(), K, Sz::<str>::YES, Sz::<u8>::YES);
    println!("{}", [0u8; W::<String>::YES as usize + 1].len());
}
