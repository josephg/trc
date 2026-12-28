// The library of a case, for rustc: the real std, and `Show`. `show!` is added from common/library.rs, word for word.
pub use std::ops::*;
pub trait Show { fn show(&self); }
macro_rules! plain { ($($t:ty)*) => { $( impl Show for $t { fn show(&self) { print!("{} ", self) } } )* } }
plain! { bool char i8 i16 i32 i64 isize u8 u16 u32 u64 usize str String }
impl Show for () { fn show(&self) { print!("() ") } }
impl<T: Show + ?Sized> Show for &T { fn show(&self) { (**self).show() } }
impl<T: Show + ?Sized> Show for &mut T { fn show(&self) { (**self).show() } }
impl<T: Show + ?Sized> Show for Box<T> { fn show(&self) { (**self).show() } }
impl<T: Show> Show for [T] { fn show(&self) { print!("[ "); for x in self { x.show() } print!("] ") } }
impl<T: Show> Show for Vec<T> { fn show(&self) { self[..].show() } }
impl<T: Show> Show for Option<T> { fn show(&self) { match self { None => print!("None "), Some(x) => { print!("Some "); x.show() } } } }
pub fn newline() { println!() }
pub fn tick() {
    static COUNT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
    let n = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    if std::env::var("LAB_TICK").is_ok_and(|at| at == n.to_string()) { panic!() }
}
pub fn fail(_: &str) -> ! { panic!() }
#[macro_export] macro_rules! show { ($($e:expr),* $(,)?) => { { $( Show::show(&$e); )* newline() } }; }
