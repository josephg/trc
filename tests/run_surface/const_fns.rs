// edition: 2024
// const fn with drops, borrows, texts, floats and wide numbers.
const fn o(x: Option<String>) -> bool { let b = x.is_some(); std::mem::forget(x); b }
const fn keep<T>(x: T) -> T { let y = x; y }
const fn none() -> Option<String> { let a: Option<String> = None; let _b = 3; a }
const N: Option<String> = none();
const V: Vec<u32> = Vec::new();
static E: [Vec<u32>; 3] = [const { Vec::new() }; 3];
const fn gcd(a: u32, b: u32) -> u32 { if b == 0 { a } else { gcd(b, a % b) } }
struct M { a: u8 } impl M { const fn set(&mut self, x: u8) -> &mut M { self.a = x; self } }
const Q: u8 = { let mut m = M { a: 1 }; m.set(7).set(9); m.a };
const S: &str = { let b = b"hello"; let (h, _) = b.split_at(4); match std::str::from_utf8(h) { Ok(s) => s, Err(_) => panic!() } };
const L: usize = S.len() + [1, 2, 3].len() + "é".len();
const F: f64 = 1.5 * 2.0 + 0.25; const C: char = 'a'; const CU: u32 = C as u32 + 1; const CC: char = match char::from_u32(CU) { Some(c) => c, None => '?' };
const BIG: u128 = 1 << 100; const NEG: i64 = i64::MIN + 1; const H: u64 = { let mut h = 0xcbf2_9ce4_8422_2325u64; let s = "abc".as_bytes(); let mut i = 0; while i < s.len() { h = (h ^ s[i] as u64).wrapping_mul(0x100_0000_01b3); i += 1 } h };
fn main() {
    println!("{} {} {:?} {:?} {:?}", o(Some("x".into())), keep(4), N, V, E);
    println!("{} {} {} {} {} {} {}", gcd(48, 18), Q, S, L, F, CC, BIG); println!("{} {:x}", NEG, H);
}
