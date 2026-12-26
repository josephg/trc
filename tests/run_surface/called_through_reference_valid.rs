struct Q<'a>(&'a u8); fn tk<'x, T, F: Fn(&'x u8, T) -> &'x u8>(f: F, x: &'x u8, t: T) -> &'x u8 { f(x, t) } fn cb<T, F: Fn(&u8, T) -> u8>(f: F, t: T) -> u8 { f(&1, t) } fn id<'a>(x: &'a u8, n: u8) -> &'a u8 { x } fn nu(x: &u8, n: Q) -> u8 { *x }
fn a(f: &fn(&u8, u8) -> u8) -> u8 { cb(f, 1) }
fn b<'x>(f: &fn(&'x u8, u8) -> &'x u8, y: &'x u8) -> &'x u8 { tk(f, y, 1) }
fn c() -> u8 { let c = |x: &u8, q: Q| *x; let z = 1; cb(c, Q(&z)) }
fn d() -> u8 { let c = |x: &u8, q: Q| *x; let z = 1; cb(&c, Q(&z)) }
fn e(c: &dyn Fn(&u8, Q) -> u8) -> u8 { let z = 1; cb(c, Q(&z)) }
fn i(c: &&fn(&u8, Q) -> u8) -> u8 { let z = 1; cb(c, Q(&z)) }
fn j() -> u8 { let z = 1; cb(&nu, Q(&z)) }
fn main() {}
