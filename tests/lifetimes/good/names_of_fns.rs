fn early<'a: 'a>() -> &'a u8 { &1 }
fn take<'a: 'a>(x: &'a u8) {}
fn st<T: 'static>(_: T) {}
fn a<'a>(x: &'a u8) { st(early::<'a>); let f: [_; 2] = [early::<'a>, early::<'static>]; }
struct N<T>(T);
fn b<'a>(x: &'a u8) { st(N(take::<'a>)); }
fn call<T: Fn() -> &'static u8>(t: T) {}
fn two<A, T: Fn() -> A>(t: T, x: A) -> A { t() }
fn c<'a, 'b>(x: &'a u8, y: &'b u8) -> (&'a u8, &'b u8) { let f = early; (two(f, x), two(f, y)) }
