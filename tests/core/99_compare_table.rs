// Every comparison operator over every kind of pointer to str, slices, dyn, a struct with such a tail and sized types: in a generic for `?Sized`, in one that knows the pointer, and with nothing generic. Each row must agree with `partial_cmp`.
use std::{cell::Cell, cmp::Ordering, rc::Rc, sync::Arc};
trait Num { fn n(&self) -> i32; } impl Num for i32 { fn n(&self) -> i32 { *self } } impl Num for (u8, i64) { fn n(&self) -> i32 { self.0 as i32 } }
impl PartialEq for dyn Num { fn eq(&self, o: &dyn Num) -> bool { self.n() == o.n() } } impl PartialOrd for dyn Num { fn partial_cmp(&self, o: &dyn Num) -> Option<Ordering> { self.n().partial_cmp(&o.n()) } }
#[derive(PartialEq, PartialOrd)] struct Tail<T: ?Sized>(u8, T); struct Own<T: ?Sized>(Box<T>);
impl<T: ?Sized + PartialEq> PartialEq for Own<T> { fn eq(&self, o: &Self) -> bool { *self.0 == *o.0 } } impl<T: ?Sized + PartialOrd> PartialOrd for Own<T> { fn partial_cmp(&self, o: &Self) -> Option<Ordering> { if *self.0 < *o.0 { Some(Ordering::Less) } else if *self.0 > *o.0 { Some(Ordering::Greater) } else if *self.0 == *o.0 { Some(Ordering::Equal) } else { None } } }
macro_rules! ops { ($a:expr, $b:expr) => { ($a == $b) as u32 | (($a != $b) as u32) << 1 | (($a < $b) as u32) << 2 | (($a <= $b) as u32) << 3 | (($a > $b) as u32) << 4 | (($a >= $b) as u32) << 5 } }
fn want(o: Option<Ordering>) -> u32 { match o { Some(Ordering::Equal) => 0b101001, Some(Ordering::Less) => 0b001110, Some(Ordering::Greater) => 0b110010, None => 0b000010 } }
fn places<T: ?Sized + PartialOrd>(a: &T, b: &T) -> [u32; 4] { let (p, q) = (&a, &b); [ops!(*a, *b), ops!(a, b), ops!(**p, **q), ops!(p, q)] }
fn muts<T: ?Sized + PartialOrd>(a: &mut T, b: &mut T) -> [u32; 2] { [ops!(*a, *b), ops!(a, b)] }
fn boxes<T: ?Sized + PartialOrd>(a: Box<T>, b: Box<T>) -> [u32; 4] { let r = [ops!(a, b), ops!(*a, *b), ops!(&*a, &*b), ops!(a.as_ref(), b.as_ref())]; let (a, b) = (Own(a), Own(b)); assert_eq!(ops!(a, b), r[0]); r }
fn counted<T: ?Sized + PartialOrd>(a: Rc<T>, b: Rc<T>, c: Arc<T>, d: Arc<T>) -> [u32; 5] { [ops!(a, b), ops!(*a, *b), ops!(c, d), ops!(*c, *d), ops!(&*a, &*d)] }
fn calls<T: ?Sized + PartialOrd>(a: &T, b: &T, n: &Cell<u32>) -> u32 { let f = |x| { n.set(n.get() + 1); x }; ops!(*f(a), *if n.get() % 2 == 1 { f(b) } else { n.set(0); b }) }
fn same<T: ?Sized + PartialOrd>(a: &T, b: &T) -> u32 { match a.partial_cmp(b) { o => { assert_eq!(a.eq(b), o == Some(Ordering::Equal)); want(o) } } }
macro_rules! table { ($name:literal, $t:ty, [$($a:expr),*]) => { {
    let mk: Vec<fn() -> Box<$t>> = vec![$(|| $a),*]; let mut row = String::new();
    for f in &mk { for g in &mk {
        let (a, b) = (f(), g()); let w = same::<$t>(&*a, &*b); let (r, c): (Rc<$t>, Arc<$t>) = (f().into(), f().into()); let (s, d): (Rc<$t>, Arc<$t>) = (g().into(), g().into());
        let (x, y): (&$t, &$t) = (&*a, &*b); let here = [ops!(*x, *y), ops!(x, y), ops!(*a, *b), ops!(&a, &b), ops!(&r, &s), ops!(*r, *s), ops!(&c, &d), ops!(*c, *d), ops!(*r, *d)];
        for (i, v) in here.iter().chain(&places::<$t>(&*a, &*b)).chain(&counted::<$t>(r, s, c, d)).chain(&[calls::<$t>(&*a, &*b, &Cell::new(0))]).chain(&muts::<$t>(&mut *f(), &mut *g())).chain(&boxes::<$t>(a, b)).enumerate() { if *v != w { println!("{} {i}: {v:06b}, want {w:06b}", $name); } }
        row.push(match w { 0b101001 => '=', 0b001110 => '<', 0b110010 => '>', _ => '?' });
    } row.push(' '); }
    println!("{}: {row}", $name);
} } }
fn main() {
    table!("str", str, ["".into(), "a".into(), "ab".into(), "b".into(), String::from("ab").into()]);
    table!("[u8]", [u8], [Box::new([]), Box::new([1]), Box::new([1, 200]), Box::new([2]), vec![1, 200].into()]); table!("[i32]", [i32], [Box::new([]), Box::new([-1]), Box::new([-1, 7]), Box::new([3])]);
    table!("[f64]", [f64], [Box::new([]), Box::new([1.0]), Box::new([f64::NAN]), Box::new([1.0, f64::NAN]), Box::new([0.0]), Box::new([-0.0])]);
    table!("[String]", [String], [Box::new([]), Box::new(["a".into()]), Box::new(["a".into(), "b".into()]), Box::new(["b".into()])]); table!("[()]", [()], [Box::new([]), Box::new([()]), Box::new([(); 5])]);
    table!("dyn", dyn Num, [Box::new(1), Box::new((1u8, 9i64)), Box::new(2), Box::new((3u8, 0i64))]); table!("i32", i32, [Box::new(1), Box::new(-1), Box::new(i32::MIN)]); table!("u128", u128, [Box::new(1), Box::new(1 << 100)]); table!("f32", f32, [Box::new(1.0), Box::new(f32::NAN)]);
    table!("tuple", (u8, &'static str), [Box::new((1, "a")), Box::new((1, "b")), Box::new((0, "z"))]); table!("array", [u16; 3], [Box::new([1, 2, 3]), Box::new([1, 2, 4])]); table!("box", Box<str>, [Box::new("a".into()), Box::new("b".into())]); table!("unit", (), [Box::new(())]); table!("option", Option<char>, [Box::new(None), Box::new(Some('a')), Box::new(Some('b'))]);
    table!("tail str", Tail<[u8]>, [Box::new(Tail(1, [1, 2])), Box::new(Tail(1, [1])), Box::new(Tail(0, [9, 9, 9])), Box::new(Tail(1, [1, 2]))]); table!("tail dyn", Tail<dyn Num>, [Box::new(Tail(1, 5)), Box::new(Tail(1, (5u8, 1i64))), Box::new(Tail(2, 0))]);
}
