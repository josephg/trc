// An `if` or `match` whose value has a type that is known only later: one arm in a register, the next in memory.
trait Mk: Sized { fn mk(n: u32) -> Option<Self>; }
impl Mk for isize { fn mk(n: u32) -> Option<isize> { (n > 0).then_some(-3) } }
impl Mk for u8 { fn mk(n: u32) -> Option<u8> { (n > 0).then_some(200) } }
impl Mk for f64 { fn mk(n: u32) -> Option<f64> { (n > 0).then_some(2.5) } }
impl Mk for &'static str { fn mk(n: u32) -> Option<&'static str> { (n > 0).then_some("some") } }
impl Mk for String { fn mk(n: u32) -> Option<String> { (n > 0).then(|| "string".into()) } }
fn d<T: Mk>(n: u32) -> Option<T> { T::mk(n) }
fn a(n: u32) -> isize { let v = if n == 9 { 7 } else { match d(n) { Some(x) => x, None => 1 } }; v }
fn b(n: u32) -> isize { let v = if n == 9 { 7 } else { match d(n) { Some(x) => x, None => return 1 } }; v }
fn c(n: u32) -> f64 { let v = if n == 9 { 7.0 } else { match d(n) { Some(x) => x, None => 1.0 } }; v }
fn e(n: u32) -> u8 { let v = match n { 9 => 7, 8 => match d(1) { Some(x) => x, None => 1 }, _ => if let Some(x) = d(n) { x } else { 1 } }; v }
fn f(n: u32) -> &'static str { let v = if n == 9 { "nine" } else { match d(n) { Some(x) => x, None => "none" } }; v }
fn g(n: u32) -> String { let v = if n == 9 { "nine".into() } else { match d(n) { Some(x) => x, None => "none".into() } }; v }
fn h(n: u32) -> isize { let v; v = if n == 9 { 7 } else { match d(n) { Some(x) => x, None => 1 } }; v }
fn j(n: u32) -> isize { let v = if n > 5 { if let Some(x) = d(n) { x } else { 7 } } else { let w = d(n).unwrap_or(5); w }; v }
fn k(n: u32) -> f64 { let v = 'b: { if n == 9 { break 'b 7.0; } if let Some(x) = d(n) { x } else { 9.0 } }; v }
fn l(n: u32) -> &'static str { let v = loop { if n > 5 { break match d(n) { Some(x) => x, None => "none" }; } break "late"; }; v }
fn m(n: u32) -> Option<u8> { let v = match n { 9 => { let Some(x) = d(n) else { return None }; x } 8 => return None, _ => if n == 1 { 5 } else { d(1)? } }; Some(v) }
struct S { a: i32, v: isize }
fn i(n: u32) -> S { S { a: 1, v: if n == 9 { 7 } else { match d(n) { Some(x) => x, None => 1 } } } }
fn parsed(s: &str) -> Result<isize, std::num::ParseIntError> { let v = if s.is_empty() { 0 } else { match s.parse() { Ok(x) => x, Err(e) => return Err(e) } }; Ok(v) }
fn main() {
    for n in [9, 8, 1, 0] { println!("{} {} {} {} {} {} {} {}", a(n), b(n), c(n), e(n), f(n), g(n), h(n), i(n).v + i(n).a as isize); println!("{} {} {} {:?}", j(n), k(n), l(n), m(n)); }
    println!("{:?} {:?} {:?}", parsed("-3"), parsed(""), parsed("x").is_err());
}
