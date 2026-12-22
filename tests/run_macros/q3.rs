extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i32) { if n < 0 { ch(45); num(-(n / 2)); ch(47); return; } if n >= 10 { num(n / 10); } ch(48 + n % 10); }
fn out(n: i32) { num(n); ch(32); }
fn strs(s: &str) { for i in 0..s.len() { ch(s.as_bytes()[i] as i32); } ch(10); }
struct D(i32); impl Drop for D { fn drop(&mut self) { ch(100); out(self.0); } } impl D { fn v(&self) -> i32 { self.0 } }
trait Me { fn me(self) -> i32; } impl Me for i32 { fn me(self) -> i32 { self + 1 } }
mod p19 { use super::*; 
    pub fn run() { assert!(1 == 1, "x {}", 4); out(1); }
}
mod p20 { use super::*; 
    pub fn run() { assert!(1 == 1,); out(1); }
}
mod p21 { use super::*; 
    pub fn run() { assert_eq!(1, 1,); assert_ne!(1, 2,); out(1); }
}
mod p24 { use super::*; 
    pub fn run() { let x: i32 = if 1 == 1 { 3 } else { unreachable!() }; out(x); }
}
mod p25 { use super::*; 
    pub fn run() { let x = match 3 { 3 => 4, _ => panic!("no") }; out(x); }
}
mod p29 { use super::*; 
    pub fn run() { strs(stringify!(a + b));  strs(stringify!(a+b)); strs(stringify!(fn f<T>(x: &T) -> i32 { x.y; })); strs(stringify!(a :: b)); strs(stringify!(a::b::<c>)); strs(stringify!(&'a mut [u8; 3])); }
}
mod p30 { use super::*; 
    pub fn run() { strs(stringify!("a\n" 'c' b'd' 1_000u32 0xff r#"x"#)); }
}
mod p31 { use super::*; 
    pub fn run() { strs(stringify!($a # ! [x] ? ~ @)); }
}
mod p32 { use super::*; macro_rules! s { ($e:expr) => { stringify!($e) } }
    pub fn run() { strs(s!(1+2)); strs(s!(a . b (c , d))); strs(s!(-1)); strs(s!(x as u8)); strs(s!(&mut x)); strs(s!([1,2,3])); strs(s!(if a { b } else { c })); strs(s!(a[ 1 ])); }
}
mod p33 { use super::*; macro_rules! s { ($e:ty) => { stringify!($e) } }
    pub fn run() { strs(s!(Vec < u8 >)); strs(s!(& 'a mut T)); strs(s!((u8,u16))); strs(s!([u8;3])); strs(s!(fn(u8)->u8)); strs(s!(* const u8)); strs(s!(dyn A+B)); }
}
mod p34 { use super::*; macro_rules! s { ($e:pat) => { stringify!($e) } }
    pub fn run() { strs(s!(Some ( x ))); strs(s!(1|2)); strs(s!(ref mut x)); strs(s!(1..=3)); strs(s!((a,b))); strs(s!(S{a,..})); }
}
mod p35 { use super::*; macro_rules! s { ($e:path) => { stringify!($e) } }
    pub fn run() { strs(s!(a :: b)); strs(s!(a::<u8>::b)); }
}
mod p36 { use super::*; macro_rules! s { ($($e:tt)*) => { stringify!($($e)*) } }
    pub fn run() { strs(s!(a :: b+1)); strs(s!(f(x,y) , z)); }
}
mod p37 { use super::*; macro_rules! s { ($e:block) => { stringify!($e) } }
    pub fn run() { strs(s!({ 1 })); strs(s!({})); }
}
mod p38 { use super::*; macro_rules! s { ($e:literal) => { stringify!($e) } }
    pub fn run() { strs(s!(-1)); strs(s!("a\"b")); strs(s!(0x1F)); strs(s!('\n')); }
}
mod p39 { use super::*; macro_rules! s { ($e:item) => { stringify!($e) } }
    pub fn run() { strs(s!(fn f() {})); strs(s!(struct S { a: u8, b: u8 })); }
}
mod p40 { use super::*; macro_rules! s { ($e:stmt) => { stringify!($e) } }
    pub fn run() { strs(s!(let x=1)); strs(s!(x=1)); }
}
mod p41 { use super::*; macro_rules! s { ($e:meta) => { stringify!($e) } }
    pub fn run() { strs(s!(a(b,c))); strs(s!(a="x")); }
}
mod p43 { use super::*; macro_rules! s { ($a:ident $l:lifetime) => { stringify!($a $l) } }
    pub fn run() { strs(s!(abc 'x)); }
}
mod p47 { use super::*; 
    pub fn run() { out(cfg!(debug_assertions) as i32); out(cfg!(target_os = "macos") as i32); out(cfg!(not(unix)) as i32); out(cfg!(any(windows, all(unix, target_arch = "aarch64"))) as i32); out(cfg!(feature = "x") as i32); out(cfg!(test) as i32); out(cfg!(panic = "abort") as i32); }
}
mod p51 { use super::*; 
    pub fn run() { core::assert!(true); std::assert_eq!(1, 1); ::std::assert!(true); ::core::assert_ne!(1, 2); out(1); }
}
mod p52 { use super::*; macro_rules! panic { () => { 5 } }
    pub fn run() { out(panic!()); }
}
mod p53 { use super::*; macro_rules! assert { ($e:expr) => { $e } }
    pub fn run() { out(assert!(5)); }
}
mod p54 { use super::*; mod a { #[macro_use] mod b { macro_rules! q { () => { 7 } } } pub fn f() -> i32 { q!() } }
    pub fn run() { out(a::f()); }
}
mod p55 { use super::*; #[macro_use] mod b { macro_rules! q { () => { 7 } } pub mod c { macro_rules! z { () => { 1 } } } }
    pub fn run() { out(q!()); }
}
fn main() {
    p19::run(); ch(10);
    p20::run(); ch(10);
    p21::run(); ch(10);
    p24::run(); ch(10);
    p25::run(); ch(10);
    p29::run(); ch(10);
    p30::run(); ch(10);
    p31::run(); ch(10);
    p32::run(); ch(10);
    p33::run(); ch(10);
    p34::run(); ch(10);
    p35::run(); ch(10);
    p36::run(); ch(10);
    p37::run(); ch(10);
    p38::run(); ch(10);
    p39::run(); ch(10);
    p40::run(); ch(10);
    p41::run(); ch(10);
    p43::run(); ch(10);
    p47::run(); ch(10);
    p51::run(); ch(10);
    p52::run(); ch(10);
    p53::run(); ch(10);
    p54::run(); ch(10);
    p55::run(); ch(10);
}
