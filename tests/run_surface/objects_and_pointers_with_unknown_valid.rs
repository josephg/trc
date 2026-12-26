
fn a() -> u32 { 1 } fn zz<T>(f: &mut dyn FnMut(u32, i64) -> T) -> T { f(1, 2) } fn zy() -> u32 { zz(&mut |x, _| x) }
fn b<'x>(x: &'x u8) -> &'x u8 { fn a<T>(f: &mut dyn FnMut(T, &u8) -> T, t: T) -> T { f(t, &2) } a(&mut |x, _| x, x) }
fn c<'x>(x: &'x u8) -> &'x u8 { fn a<T>(f: &mut dyn FnMut((T, &u8)) -> T, t: T) -> T { f((t, &2)) } a(&mut |(x, _)| x, x) }
fn d<'x>(x: &'x u8, z: Option<&'x dyn Fn((&'x u8, &u8)) -> u8>) -> u8 { fn a<T>(f: Option<&dyn Fn((T, &u8)) -> u8>, t: T) -> u8 { f.unwrap()((t, &2)) } a(z, x) }
fn e<'x>(x: &'x u8, z: fn((&'x u8, &u8)) -> u8) -> u8 { fn a<T>(f: &mut fn((T, &u8)) -> u8, t: T) -> u8 { f((t, &2)) } a(&mut { z }, x) }
fn main() {}
