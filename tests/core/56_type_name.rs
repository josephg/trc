use std::any::{type_name, type_name_of_val};
use std::marker::PhantomData;
mod m { pub struct S<T>(pub T); pub trait Tr<X> { type O; } impl Tr<u8> for i32 { type O = S<bool>; } pub fn f<T>() {} impl<T> S<T> { pub fn meth(&self) {} pub fn local() -> &'static str { struct In; std::any::type_name::<In>() } } pub enum E { A } pub mod deep { pub struct D<const N: usize, const C: char>; } }
use m::Tr;
struct Top; fn gen<T: ?Sized>() -> &'static str { type_name::<T>() }
fn show<T: ?Sized>() { println!("{} {}", type_name::<T>(), gen::<&T>()); }
fn main() {
    show::<i32>(); show::<str>(); show::<[u8]>(); show::<[m::S<Top>; 3]>(); show::<(i32, &'static mut str)>(); show::<(u8,)>(); show::<()>(); show::<*const u8>(); show::<*mut [u16]>();
    show::<m::E>(); show::<m::deep::D<3, 'x'>>(); show::<Option<Result<u8, String2>>>(); show::<<i32 as Tr<u8>>::O>(); show::<fn(u8, &str) -> bool>(); show::<unsafe extern "C" fn()>(); show::<PhantomData<Top>>();
    show::<dyn std::fmt::Debug>(); show::<dyn Fn(i32) -> u8 + Send>(); show::<&dyn Tr<u8, O = m::S<i8>>>();
    println!("{}", m::S::<i32>::local()); println!("{:?} {:?}", PhantomData::<m::S<u8>>, PhantomData::<str>);
    println!("{} {} {}", type_name_of_val(&m::f::<u8>), type_name_of_val(&main), type_name_of_val(&5u8)); println!("{}", type_name_of_val(&m::S::<u8>::meth));
    struct Local; enum Loc2<T> { _A(T) } println!("{} {}", type_name::<Local>(), type_name::<Loc2<Local>>()); { struct Inner; println!("{}", type_name::<Inner>()); }
    let c = |x: i32| x; println!("{}", type_name_of_val(&c)); show::<std::ops::Range<usize>>(); show::<std::cell::Cell<char>>(); show::<std::slice::Iter<'static, u8>>(); show::<std::num::NonZeroU8>();
}
struct String2;
