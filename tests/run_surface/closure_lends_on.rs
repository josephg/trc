// A reference that goes where one is expected is lent on: the closure has what it points to, and may outlive the variable.
fn txt(s: &str) -> usize { s.len() }
fn take<T: ?Sized>(_: &T) -> usize { 1 }
fn raw(p: *const u8) -> bool { p.is_null() }
trait Show { fn show(&self) -> usize; }
impl Show for u8 { fn show(&self) -> usize { *self as usize } }
struct W<'a>(&'a u8);
struct N<'a> { s: &'a u8 }

type Made<'a, T> = Box<dyn Fn() -> T + 'a>;
fn argument<'a>(s: &'a str) -> Made<'a, usize> { Box::new(|| txt(s)) }
fn generic<'a, T: ?Sized>(s: &'a T) -> Made<'a, usize> { Box::new(|| take(s)) }
fn method<'a, T: ?Sized + Show>(s: &'a T) -> Made<'a, usize> { Box::new(|| T::show(s) + <T as Show>::show(s)) }
fn with_type<'a>(s: &'a str) -> Made<'a, usize> { Box::new(|| { let t: &str = s; txt(t) }) }
fn unsized_<'a>(s: &'a [u8; 3]) -> Made<'a, usize> { Box::new(|| { let t: &[u8] = s; t.len() }) }
fn string<'a>(s: &'a String) -> Made<'a, usize> { Box::new(|| txt(s)) }
fn twice<'a>(s: &'a &'a str) -> Made<'a, usize> { Box::new(|| txt(s)) }
fn fields<'a>(s: &'a u8) -> Made<'a, u8> { Box::new(|| *W(s).0 + *N { s }.s) }
fn pointer<'a>(s: &'a u8) -> Made<'a, bool> { Box::new(|| raw(s)) }
fn wide<'a>(s: &'a [u32], d: &'a dyn Show, n: Named<'a>) -> Made<'a, usize> {
    Box::new(|| { let (t, e): (&[u32], &dyn Show) = (s, d); let of: &str = n.s; let u: &[u32]; u = s; t.len() * 100 + u[1] as usize * 10 + e.show() + of.len() })
}
struct Named<'a> { s: &'a str, _n: u8 }
#[inline(never)]
fn dirt(n: usize) -> usize { let a = [n; 200]; a.iter().map(|x| std::hint::black_box(*x)).sum() }
fn deeper<'a>(s: &'a str) -> Made<'a, usize> { Box::new(|| (|| txt(s))()) }

fn main() {
    let text = String::from("four");
    println!("{} {} {} {}", argument("abc")(), generic("abc")(), method(&3u8)(), with_type("ab")());
    println!("{} {} {} {}", unsized_(&[1, 2, 3])(), string(&text)(), twice(&"five5")(), fields(&4)());
    println!("{} {}", pointer(&1)(), deeper("abcdef")());
    let (f, g, l) = (with_type("ab"), wide(&[1, 2, 3], &5u8, Named { s: "xyz", _n: 1 }), unsized_(&[1, 2, 3]));
    dirt(77);
    println!("{} {} {}", f(), g(), l());
    let (mut s, other) = ("one", "three");
    let old = || txt(s);
    s = other;
    println!("{} {}", old(), txt(s));
}
