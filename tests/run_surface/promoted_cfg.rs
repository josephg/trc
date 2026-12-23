// What is borrowed for good, with attributes in front of its parts.
struct V { a: fn(u32) -> u32, #[allow(dead_code)] b: usize, #[cfg(any())] c: Nothing, d: Option<&'static str> }
struct T(u8, #[allow(dead_code)] u16);
fn f<const N: u32>(x: u32) -> u32 { x + N }
fn v<const N: u32>() -> &'static V { let v = &V { #[cfg(all())] a: f::<N>, b: 3, #[cfg(any())] c: Nothing, #[cfg(any())] d: None, #[cfg(all())] d: Some("d") }; v }
fn l(i: u32) -> &'static [u32] { if i == 0 { &[#[cfg(any())] 9, 1, #[cfg(all())] 2, #[cfg(any())] 3] } else { &[#[cfg(all())] 7, 8, #[allow(unused)] 9] } }
fn e() -> &'static [u8] { &[#[cfg(any())] 1] }
fn t() -> &'static T { &T(#[cfg(all())] 4, #[cfg(any())] 6, #[cfg(all())] 5) }
fn over(n: u32) -> u32 { let a = [n; 64]; a.iter().sum() }
fn main() {
    let (a, b, c, d, z) = (v::<3>(), v::<4>(), l(0), l(1), t());
    println!("{}", over(3));
    println!("{} {} {} {:?} {:?} {:?} {:?} {} {}", (a.a)(1), (b.a)(1), a.b, a.d, c, d, e(), z.0, z.1);
}
