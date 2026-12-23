// When arguments of formatting macros are evaluated, how long they live, what closures capture, and names in the string.
use std::fmt::{self, Arguments, Debug, Display, Formatter, Write};
struct D(&'static str);
impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
impl Display for D { fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result { f.write_str(self.0) } }
struct Nested;
impl Display for Nested { fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result { print!("[inner]"); f.write_str("nested") } }
fn d(s: &'static str) -> D { println!("make {s}"); D(s) }
fn show(a: Arguments) { println!("<{a}> {:?}", a.as_str()); }
fn tail() -> impl Display { let x = D("tail"); println!("{}", x); x }
fn gen<T: Display + ?Sized>(t: &T) { println!("{t} {}", t); }
fn dbg<T: Debug + ?Sized>(t: &T) { println!("{t:?} {:?}", &t); }
macro_rules! log { ($($t:tt)*) => { println!("log: {}", format_args!($($t)*)) } }
macro_rules! named { ($x:ident) => { println!("{}", $x); } }
macro_rules! hyg { ($e:expr) => { let x = 1; println!("{x} {}", $e); } }
const K: i32 = 7; static ST: &str = "static";
const A: Arguments = format_args!("const text");
struct M { v: i32 }
impl M { fn m(&self) { println!("{} {self}", self.v); } }
impl Display for M { fn fmt(&self, f: &mut Formatter) -> fmt::Result { let M { v } = self; write!(f, "M{v}") } }
fn never() -> ! { println!("never"); std::process::exit(3) }
fn big(n: usize) -> bool { n > 2 }
fn main() {
    println!("{} {}", d("a"), d("b"));
    let r = write!(W, "{}", d("w")); println!("{:?}", r);
    let x = d("x"); println!("{x} {x}");
    show(format_args!("{}!", d("arg"))); show(format_args!("lit")); show(format_args!("lit {}", "eral")); show(A);
    println!("{}", tail());
    println!("{} {}", Nested, Nested);
    gen("str"); gen(&5); gen(&&&5u8); dbg("str"); dbg(&[1, 2][..]); dbg(&(1, "x"));
    log!("{} {:02}", K, 3); log!("none"); let n = 4; log!("{n} {K} {ST}");
    named!(n); let x = 5; hyg!(x); hyg!(x + 1);
    M { v: 3 }.m();
    let mut count = 0;
    let mut f = |s: &str| { count += 1; println!("{s} {n} {count}"); };
    f("one"); f("two");
    let g = move || println!("{x} {}", n); g(); g();
    println!("{count}");
    let y; println!("{}", { y = 3; y + 1 }); println!("{y}");
    for i in 0..3 { println!("{i}{}", if big(i) { "!" } else { "" }); if i == 1 { continue; } print!("{}", match i { 0 => "zero\n", _ => { println!("other"); "last\n" } }); }
    let s = loop { break println!("in break {}", 1); }; println!("{:?}", s);
    let v = [1.5f32, 2.5]; println!("{} {:?} {}", v[1], v, v[0] as i32);
    let mut z = 1; println!("{} {}", { z += 1; z }, z); let p = &mut z; *p += 1; println!("{p} {}", *p);
    let i = 3; println!("{} {}", i.max(4), (1..=i).sum::<i32>()); let big = 1u64 << 40u8; println!("{}", big as i64 + 0);
    let l = 5; let _: u8 = l; println!("{l} {:?}", -1.0f32); let w = 6; println!("{l:>w$}|{:>1$}|{l:>0$}", 4, w);
    let r#type = 8; println!("{}", r#type); let r#fn = 1; println!("{type}{0}", r#fn, type = r#type);
    println!("{}", unsafe { *(&n as *const i32) }); println!("{}", &&n); println!("{:?}", (|| 5)());
    assert_eq!(1, 1, "{} {n}", x); if x == 9 { panic!("{x} {}", y); }
    let t = (1, D("t")); println!("{} {}", t.0, t.1); let (a, ref b) = t; println!("{a} {b}");
    print!("partial"); print!(" line\nrest"); println!(); print!("before exit");
    println!("{}", never());
}
struct W; impl Write for W { fn write_str(&mut self, s: &str) -> fmt::Result { print!("W:{s};"); Ok(()) } }
