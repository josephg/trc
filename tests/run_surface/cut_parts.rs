// `#[cfg]` that cuts out parameters, elements that macros make and what is behind the value of a block; its value from a fragment; `where` with a `,` at the end before fields that look like items.
macro_rules! kept {
    ([$e:expr] [] [$(#[$($m:tt)*])*]) => { $(#[$($m)*])* { $e } };
    ([$e:expr] [#[cfg $($a:tt)*] $($r:tt)*] [$($d:tt)*]) => { kept! { [$e] [$($r)*] [$($d)* #[cfg $($a)*]] } };
    ([$e:expr] [#[$o:ident $($a:tt)*] $($r:tt)*] [$($d:tt)*]) => { kept! { [$e] [$($r)*] [$($d)*] } };
}
macro_rules! list { ($($(#[$($a:tt)*])* = $v:expr;)*) => { &[$( kept! { [$v] [$(#[$($a)*])*] [] } ),*] } }
struct Two { a: u8, b: u8 }
impl Two { fn new(a: u8, #[cfg(all())] b: u8, #[cfg(any())] b: Result<
    u8, u16,
  >,) -> Self { Two { a, b } } }
fn pick(#[cfg(any())] mut a: Vec<(u8, u8),>, #[cfg(all())] a: u8, #[allow(unused)] b: u8) -> u8 { a }
fn or(r: Option<u8>) -> Result<u8, u8> { match r { Some(3) => return Ok(9), #[cfg(any())] _ => {} #[cfg(all())] _ => Err(1), } #[cfg(any())] { Err(2) } }
fn last(r: Option<u8>) -> u8 { { r.unwrap_or(9) } #[cfg(any())] let x = 5; #[cfg(any())] return 7; }
fn os() -> u8 { macro_rules! by { ($(($e:expr, $n:expr)),*) => { #[cfg(any($(panic = $e),*))] fn it() -> u8 { $( #[cfg(panic = $e)] { return $n; } )* } #[cfg(not(any($(panic = $e),*)))] fn it() -> u8 { 0 } it() } } by! { ("abort", 5), ("unwind", 5) } }
mod w { pub struct H(pub i32); pub type A<T> = <T as super::Has>::Abi; }
trait Has { type Abi; } impl Has for u8 { type Abi = i32; }
struct Table<T> where T: Has + 'static, { pub b: u8, pub value: unsafe extern "C" fn(at: *mut u8, r: *mut self::w::A<T>) -> self::w::H, pub t: std::marker::PhantomData<T>, }
unsafe extern "C" fn value(_: *mut u8, r: *mut i32) -> w::H { unsafe { *r = 5; } w::H(1) }
macro_rules! shifted { ($t:ty) => { (1 as $t << 3) as u64 + (1 as $t < 3) as u64 } }
fn pair<'a>(p: Option<(*const u8, *mut u16)>) -> Option<(&'a u8, &'a mut u16)> { p.map(|(a, b)| (unsafe { &*a }, unsafe { &mut *b })) }
fn none(p: *const u16, n: usize) -> usize { n + p.is_null() as usize }
fn main() {
    let l: &[u8] = list! { #[cfg(any())] = 1; #[doc = "x"] = 2; #[cfg(all())] = 3; #[doc = "y"] #[cfg(any())] = 4; = 5; }; println!("{l:?}");
    let t = Two::new(1, 2); println!("{} {} {}", t.a, t.b, pick(3, 4));
    println!("{:?} {:?} {} {}", or(None), or(Some(3)), last(None), os());
    let t = Table::<u8> { b: 7, value, t: std::marker::PhantomData }; let mut r = 0; let h = unsafe { (t.value)(std::ptr::null_mut(), &mut r) }; println!("{} {} {r}", t.b, h.0);
    println!("{} {}", shifted!(u8), shifted!(i64));
    let (a, mut b) = (1u8, 2u16); if let Some((x, y)) = pair(Some((&a, &mut b))) { *y += *x as u16; } println!("{b}");
    println!("{}", none(&[] as *const _, 0));
}
