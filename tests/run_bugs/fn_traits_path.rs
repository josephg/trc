// `Fn<(A,)>` needs `unboxed_closures` in types and bounds, but not in the path of a value.
#![feature(fn_traits)]
fn f<T: FnOnce() -> u8>(t: T) -> u8 { let g = <T as FnOnce<()>>::call_once; g(t, ()) }
fn main() { println!("{}", f(|| 3)); }
