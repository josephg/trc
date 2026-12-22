// What `?` gives is a value of its own, and `?` in heads and after blocks.
struct D(u8);
impl Drop for D { fn drop(&mut self) { p(self.0); } }
struct P { a: D, b: D }
fn o<T>(t: T) -> Option<T> { Some(t) }
fn mk() -> P { P { a: D(b'a'), b: D(b'b') } }
fn f() -> Option<u8> { let P { a: x, b: ref y } = o(mk())?; p(b'0'); Some(1) }
fn g() -> Option<u8> { let P { a: ref x, b: y } = o(mk())?; p(b'0'); Some(1) }
fn h() -> Option<u8> { let ref y = o(mk())?; p(b'0'); Some(1) }
fn i() -> Option<u8> { let P { a: x, b: y } = o(mk())?; p(b'0'); Some(1) }
fn j() -> Option<u8> { let P { a: x, .. } = o(mk())?; p(b'0'); Some(1) }
fn k() -> Option<u8> { let y = &o(mk())?; p(b'0'); Some(1) }
fn l() -> Option<u8> { let y = &o(mk())?.a; p(b'0'); Some(1) }
fn m() -> Option<u8> { let y = (&o(mk())?.a).0; p(b'0'); Some(1) }
fn n() -> Option<u8> { let y = match o(mk())? { P { a, .. } => { p(b'1'); a } }; p(b'0'); Some(1) }
fn q() { let P { a: x, b: ref y } = match 1 { 1 => mk(), _ => mk() }; p(b'0'); }
fn heads() -> Option<i32> {
    match o(1)? { 1 => { } _ => { } } if o(true)? { } while o(false)? { } for _ in o(1)?..3 { }
    match 1 { 1 => o(2), _ => None }?;
    let x = match 1 { 1 => o(2), _ => None }?;
    if x == 2 { Some(Some(3)) } else { None }?;
    { o(4) }?;
    if x == 2 { Some(Some(3)) } else { None }?
}
extern "C" { fn putchar(c: i32) -> i32; }
fn p(c: u8) { unsafe { putchar(c as i32); } }
fn main() { f(); p(10); g(); p(10); h(); p(10); i(); p(10); j(); p(10); k(); p(10); l(); p(10); m(); p(10); n(); p(10); q(); p(10); p(b'0' + heads().unwrap() as u8); p(10); }
