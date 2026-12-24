// Pointers of two words in the signatures of `extern "C"` fns travel as structs of two words.
#![allow(improper_ctypes_definitions)]
use std::fmt::Debug;
extern "C" fn len(s: &str) -> usize { s.len() }
extern "C" fn first<'a>(n: u32, s: &'a [u8], k: f64, t: &'a str) -> &'a [u8] { println!("{n} {k} {t}"); &s[1..] }
extern "C" fn many(a: u64, b: u64, c: u64, d: u64, e: u64, s: &str, f: u64, t: &str, g: u8, u: &str) -> u64 { println!("{s} {t} {u}"); a + b + c + d + e + f + g as u64 }
extern "C" fn show(x: &dyn Debug) -> &dyn Debug { println!("{x:?}"); x }
extern "C" fn boxed(x: Box<dyn Fn(i32) -> i32>) -> Box<dyn Fn(i32) -> i32> { let y = x(1); Box::new(move |a| x(a) + y) }
extern "C" fn mutate(x: &mut [i32]) { x[0] += 1; x.reverse(); }
extern "C" fn opt(x: Option<&str>) -> Option<&str> { x.map(|x| &x[1..]) }
extern "C" fn gen<T: Debug + ?Sized>(x: &T, y: &str) -> usize { println!("{x:?} {y}"); y.len() }
extern "C" fn raw(x: *const [u16]) -> *const [u16] { x }
const extern "C" fn konst(x: &[u8; 3]) -> &[u8] { x }
const extern "C" fn klen(x: &[u8], y: &str) -> usize { x.len() * 10 + y.len() }
const K: &[u8] = konst(&[4, 5, 6]);
const L: usize = klen(&[1, 2], "abc");
trait Tr { extern "C" fn a(&self, s: &str) -> usize; extern "C" fn b(&self) -> &str { "dflt" } }
impl Tr for str { extern "C" fn a(&self, s: &str) -> usize { self.len() * 100 + s.len() } extern "C" fn b(&self) -> &str { &self[1..] } }
impl Tr for u8 { extern "C" fn a(&self, s: &str) -> usize { *self as usize + s.len() } }
struct S;
impl S { extern "C" fn m(&self, x: &str) -> usize { x.len() } }
fn main() {
    println!("{}", len("hello"));
    println!("{:?}", first(7, &[1, 2, 3], 1.5, "x y"));
    println!("{}", many(1, 2, 3, 4, 5, "one", 6, "two", 7, "three"));
    println!("{:?}", show(&vec![1, 2]));
    println!("{}", boxed(Box::new(|x| x * 2))(10));
    let mut v = [1, 2, 3]; mutate(&mut v); println!("{v:?}");
    println!("{:?} {:?}", opt(Some("abc")), opt(None));
    println!("{} {}", gen("un", "sized"), gen(&5, "no"));
    let a = [1u16, 2]; println!("{}", unsafe { &*raw(&a) }.len());
    println!("{K:?} {L} {:?}", konst(&[7, 8, 9]));
    println!("{} {} {}", "abc".a("de"), "abc".b(), 3u8.a("xy"));
    let d: &dyn Tr = &4u8; println!("{} {}", d.a("four"), d.b());
    println!("{}", S.m("method"));
    let f: extern "C" fn(&str) -> usize = len; println!("{}", f("pointer"));
    let f: for<'a> extern "C" fn(u32, &'a [u8], f64, &'a str) -> &'a [u8] = first; println!("{:?}", f(1, &[9, 8], 0.5, "p"));
    let mut n = 0;
    let s = String::from("moved"); n += len(&s); n += len({ n += 1; &s[2..] }); println!("{n}");
}
