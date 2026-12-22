// Borrowed constants of many types: ranges, casts, pointers, slices, structs, consts with a `Cell` or a `Drop` type; each lives on.
#![allow(warnings)]
#[inline(never)] fn clob() -> i32 { let a = [77i32; 64]; let mut s = 0; for i in 0..64 { s += a[i]; } s }
struct P(i32, i32); struct N(i32); struct Q { a: i32, b: (i32, [i32; 2]) } enum En { A(i32), B { x: i32 } } struct Uz; const IX: usize = 1; #[derive(Clone, Copy)] enum Ez { A, B = 9 } type Al = i64; const KEZ: Ez = Ez::B;
const K: i32 = 21; const KP: P = P(22, 23); const KA: [i32; 3] = [24, 25, 26]; const KQ: Q = Q { a: 27, b: (28, [29, 30]) }; const KR: &i32 = &31; const KN: Option<i32> = Some(32); static ST: i32 = 33; const KE: En = En::B { x: 34 };
trait Tr { const C: i32; const D: P = P(41, 42); const F: [i32; 2] = [Self::C, 43]; } impl Tr for u8 { const C: i32 = 44; } impl Tr for u16 { const C: i32 = 45; const D: P = P(46, 47); } struct G<T>(T); impl<T: Tr> G<T> { const X: i32 = T::C + 1; const Y: P = P(T::C, 48); } impl N { const M: i32 = 49; const MM: i32 = -1; const Z: Self = N(50); fn sf() -> &'static N { Self(5).nn() } fn nn(&self) -> &N { self } fn r(&self) -> &i32 { &self.0 } } impl P { fn r(&self) -> &i32 { &self.1 } } impl Q { fn r(&self) -> &i32 { &self.a } }
trait Ar { fn me(&self) -> &Self { self } } impl<T> Ar for T {} macro_rules! m { ($e:expr) => { $e } } macro_rules! mb { ($($t:tt)*) => { { $($t)* } } } const fn cf() -> i32 { 51 }
use std::ops::*; #[derive(Clone, Copy)] enum Ea { X = 60, Y } const RG: Range<i32> = 61..62; const FN: Option<fn() -> i32> = Some(cf2); fn cf2() -> i32 { 63 } const SL: &[i32] = &[64, 65, 66]; const NZ: Option<&str> = Some("abc"); const CB: Option<std::cell::Cell<i32>> = None;
struct Dr(i32); impl Drop for Dr { fn drop(&mut self) { self.0 = 0; } } fn cat(x: &[i32]) -> i32 { let mut s = 0; for i in x { s = s * 100 + *i; } s }
fn f0() -> &'static Range<i32> { &(0..5) }
fn f1() -> &'static Range<i32> { &(K..5 + 1) }
fn f2() -> &'static RangeInclusive<i32> { &(1..=5) }
fn f3() -> &'static RangeFrom<i32> { &(K..) }
fn f4() -> &'static RangeTo<i32> { &(..7) }
fn f5() -> &'static RangeToInclusive<i32> { &(..=7) }
fn f6() -> &'static Range<i32> { { let ref r = 0..5; r } }
fn f7() -> &'static Range<i32> { { let ref r = (0..5); r } }
fn f8() -> &'static Range<i32> { &RG }
fn f9() -> &'static (Range<i32>, i32) { &(3..4, 5) }
fn f10() -> &'static Option<Range<i32>> { &Some(1..2) }
fn f11() -> &'static i32 { &(Ea::Y as i32) }
fn f12() -> &'static i32 { &(Ea::X as i32 + 1) }
fn f13() -> &'static i32 { &(5 as Al as i32) }
fn f14() -> &'static Al { &(5 as Al) }
fn f15() -> &'static Al { { let ref x = 5 as Al; x } }
fn f16() -> &'static *const u8 { &(16 as *const u8) }
fn f17() -> &'static *const u8 { &std::ptr::null() }
fn f18() -> &'static *const u8 { &std::ptr::null::<u8>() }
fn f19() -> &'static usize { &std::mem::size_of::<u64>() }
fn f20() -> &'static usize { &std::mem::align_of::<u32>() }
fn f21() -> &'static usize { &(std::mem::size_of::<u64>() + 1) }
fn f22() -> &'static Option<usize> { &Some(std::mem::size_of::<u64>()) }
fn f23() -> &'static usize { { let ref x = std::mem::size_of::<u64>(); x } }
fn f24() -> &'static usize { std::mem::size_of::<u64>().me() }
fn f25() -> &'static f64 { &1.5 }
fn f26() -> &'static f64 { &(1.5 + 2.0) }
fn f27() -> &'static f64 { &-1.5 }
fn f28() -> &'static f64 { { let ref x = -1.5; x } }
fn f29() -> &'static f64 { &(1.0 / 2.0) }
fn f30() -> &'static char { &'a' }
fn f31() -> &'static bool { &('a' < 'b') }
fn f32() -> &'static bool { &!true }
fn f33() -> &'static u8 { &b"abc"[1] }
fn f34() -> &'static [u8; 3] { &*b"abc" }
fn f35() -> &'static [u8; 3] { { let ref x = *b"abc"; x } }
fn f36() -> &'static str { &*"abc" }
fn f37() -> &'static &'static str { &"abc" }
fn f38() -> &'static [i32] { &[1, 2, 3][..] }
fn f39() -> &'static [i32] { &[1, 2, 3][1..] }
fn f40() -> &'static [i32] { &KA[1..] }
fn f41() -> &'static [i32] { &(KA)[1..] }
fn f42() -> &'static [i32] { &SL[1..] }
fn f43() -> &'static [i32] { &*SL }
fn f44() -> &'static i32 { &SL[1] }
fn f45() -> &'static [i32] { &m!([1, 2, 3])[1..] }
fn f46() -> &'static [i32] { { let [_, ref x @ ..] = [1, 2, 3]; x } }
fn f47() -> &'static [i32] { { let [_, x @ ..] = &[1, 2, 3]; x } }
fn f48() -> &'static [i32] { match [1, 2, K] { [_, ref x @ ..] => x } }
fn f49() -> &'static [i32] { [1, 2, 3].as_slice() }
fn f50() -> &'static [i32] { KA.as_slice() }
fn f51() -> &'static [i32] { &const { [1, 2, 3] } }
fn f52() -> &'static [i32] { const { &[1, 2, 3] } }
fn f53() -> &'static [i32] { const { [1, 2, 3] }.as_slice() }
fn f54() -> &'static [i32] { &[const { 1 }, const { K }] }
fn f55() -> &'static [i32] { &[const { K }; 3] }
fn f56() -> &'static [i32] { &[K, KP.1, KA[2]] }
fn f57() -> &'static Option<fn() -> i32> { &FN }
fn f58() -> &'static fn() -> i32 { &(cf2 as fn() -> i32) }
fn f59() -> &'static Option<fn() -> i32> { &Some(cf2) }
fn f60() -> &'static (i32, fn() -> i32) { &(1, cf2) }
fn f61() -> &'static [fn() -> i32; 2] { &[cf2, cf2] }
fn f62() -> &'static Option<std::cell::Cell<i32>> { &CB }
fn f63() -> &'static Option<std::cell::Cell<i32>> { &None }
fn f64() -> &'static Option<std::cell::Cell<i32>> { &const { None } }
fn f65() -> &'static Option<Dr> { &None }
fn f66() -> &'static (Option<Dr>, i32) { &(None, 7) }
fn f67() -> &'static (Option<Dr>, i32) { &const { (None, 7) } }
fn f68() -> &'static (Option<Dr>, i32) { { let ref x = (None, 7); x } }
fn f69() -> &'static Option<&'static i32> { &Some(&5) }
fn f70() -> &'static Option<&'static i32> { &Some(&const { 5 }) }
fn f71() -> &'static &'static (i32, &'static i32) { &&(1, &2) }
fn f72() -> &'static &'static &'static i32 { &&&9 }
fn f73() -> &'static &'static i32 { &&const { 9 } }
fn f74() -> &'static &'static i32 { &&m!(9) }
fn f75() -> &'static &'static i32 { &(&(9)) }
fn f76() -> &'static u128 { &(1 << 100) }
fn f77() -> &'static u128 { &5 }
fn f78() -> &'static i128 { { let ref x = -5; x } }
fn f79() -> &'static i8 { &-128 }
fn f80() -> &'static u8 { &(255 - 1) }
fn f81() -> &'static u8 { { let ref x = !1; x } }
fn f82() -> &'static Q { &Q { a: 1, b: (2, [3, 4]) } }
fn f83() -> &'static Q { &Q { a: 1, ..KQ } }
fn f84() -> &'static Q { &{ KQ } }
fn f85() -> &'static Q { &(KQ) }
fn f86() -> &'static Q { &const { KQ } }
fn f87() -> &'static En { &En::B { x: 5 } }
fn f88() -> &'static En { &{ En::A(5) } }
fn f89() -> &'static i32 { match KQ { Q { ref a, .. } => a } }
fn f90() -> &'static i32 { match KE { En::B { ref x } => x, _ => &1 } }
fn f91() -> &'static i32 { { let Q { b: (_, [_, ref x]), .. } = KQ; x } }
fn f92() -> &'static i32 { { let Q { b: (_, [_, x]), .. } = &KQ; x } }
fn f93() -> &'static i32 { { let Some(x) = &KN else { return &1 }; x } }
fn f94() -> &'static i32 { KN.as_ref().unwrap() }
fn f95() -> &'static i32 { KP.r() }
fn f96() -> &'static i32 { N::Z.r() }
fn f97() -> &'static i32 { N(5).r() }
fn f98() -> &'static i32 { Q { a: 5, b: KQ.b }.r() }
fn f99() -> &'static i32 { G::<u8>::Y.r() }
fn f100() -> &'static i32 { <u8 as Tr>::D.r() }
fn f101() -> &'static i32 { const { N(5) }.r() }
fn f102() -> &'static i32 { { let x = { N(5) }.r(); x } }
fn f103() -> &'static i32 { { let x = unsafe { N(5) }.r(); x } }
fn f104() -> &'static i32 { ({ N(5) }.r()) }
fn f105() -> &'static [i32] { &unsafe { [1, 2, 3] } }
fn f106() -> &'static [i32] { &{ [1, 2, 3] } }
fn f107() -> &'static i32 { m!(N(5)).r() }
fn f108() -> &'static i32 { mb!(N(5)).r() }
fn f109() -> &'static i32 { (N(5)).r() }
fn f110() -> &'static i32 { unsafe { N(5) }.r() }
fn f111() -> &'static i32 { (const { N(5) }).r() }
fn f112() -> &'static i32 { [N(5), N(6)][1].r() }
fn f113() -> &'static i32 { [N(5), N(6)].last().unwrap().r() }
fn f114() -> &'static i32 { (1, N(6)).1.r() }
fn f115() -> &'static i32 { ((1, N(6)), 2).0.1.r() }
extern "C" { fn putchar(c: i32) -> i32; } fn num(n: i64) { unsafe { if n < 0 { putchar(45); return num(-n); } if n > 9 { num(n / 10); } putchar(48 + (n % 10) as i32); } } fn out(i: i32, x: i32) { num(i as i64); unsafe { putchar(32); } num(x as i64); unsafe { putchar(10); } }
fn main() {

    { let r = f0(); let s = clob(); out(0, r.start * 10 + r.end); }
    { let r = f1(); let s = clob(); out(1, r.start * 10 + r.end); }
    { let r = f2(); let s = clob(); out(2, *r.start() * 10 + *r.end()); }
    { let r = f3(); let s = clob(); out(3, r.start); }
    { let r = f4(); let s = clob(); out(4, r.end); }
    { let r = f5(); let s = clob(); out(5, r.end); }
    { let r = f6(); let s = clob(); out(6, r.end); }
    { let r = f7(); let s = clob(); out(7, r.end); }
    { let r = f8(); let s = clob(); out(8, r.end); }
    { let r = f9(); let s = clob(); out(9, r.0.start + r.1); }
    { let r = f10(); let s = clob(); out(10, r.clone().unwrap().end); }
    { let r = f11(); let s = clob(); out(11, *r); }
    { let r = f12(); let s = clob(); out(12, *r); }
    { let r = f13(); let s = clob(); out(13, *r); }
    { let r = f14(); let s = clob(); out(14, *r as i32); }
    { let r = f15(); let s = clob(); out(15, *r as i32); }
    { let r = f16(); let s = clob(); out(16, *r as usize as i32); }
    { let r = f17(); let s = clob(); out(17, *r as usize as i32); }
    { let r = f18(); let s = clob(); out(18, *r as usize as i32); }
    { let r = f19(); let s = clob(); out(19, *r as i32); }
    { let r = f20(); let s = clob(); out(20, *r as i32); }
    { let r = f21(); let s = clob(); out(21, *r as i32); }
    { let r = f22(); let s = clob(); out(22, r.unwrap() as i32); }
    { let r = f23(); let s = clob(); out(23, *r as i32); }
    { let r = f24(); let s = clob(); out(24, *r as i32); }
    { let r = f25(); let s = clob(); out(25, (*r * 10.0) as i32); }
    { let r = f26(); let s = clob(); out(26, (*r * 10.0) as i32); }
    { let r = f27(); let s = clob(); out(27, (*r * 10.0) as i32); }
    { let r = f28(); let s = clob(); out(28, (*r * 10.0) as i32); }
    { let r = f29(); let s = clob(); out(29, (*r * 10.0) as i32); }
    { let r = f30(); let s = clob(); out(30, *r as i32); }
    { let r = f31(); let s = clob(); out(31, *r as i32); }
    { let r = f32(); let s = clob(); out(32, *r as i32); }
    { let r = f33(); let s = clob(); out(33, *r as i32); }
    { let r = f34(); let s = clob(); out(34, r[2] as i32); }
    { let r = f35(); let s = clob(); out(35, r[2] as i32); }
    { let r = f36(); let s = clob(); out(36, r.len() as i32); }
    { let r = f37(); let s = clob(); out(37, r.len() as i32); }
    { let r = f38(); let s = clob(); out(38, cat(r)); }
    { let r = f39(); let s = clob(); out(39, cat(r)); }
    { let r = f40(); let s = clob(); out(40, cat(r)); }
    { let r = f41(); let s = clob(); out(41, cat(r)); }
    { let r = f42(); let s = clob(); out(42, cat(r)); }
    { let r = f43(); let s = clob(); out(43, cat(r)); }
    { let r = f44(); let s = clob(); out(44, *r); }
    { let r = f45(); let s = clob(); out(45, cat(r)); }
    { let r = f46(); let s = clob(); out(46, cat(r)); }
    { let r = f47(); let s = clob(); out(47, cat(r)); }
    { let r = f48(); let s = clob(); out(48, cat(r)); }
    { let r = f49(); let s = clob(); out(49, cat(r)); }
    { let r = f50(); let s = clob(); out(50, cat(r)); }
    { let r = f51(); let s = clob(); out(51, cat(r)); }
    { let r = f52(); let s = clob(); out(52, cat(r)); }
    { let r = f53(); let s = clob(); out(53, cat(r)); }
    { let r = f54(); let s = clob(); out(54, cat(r)); }
    { let r = f55(); let s = clob(); out(55, cat(r)); }
    { let r = f56(); let s = clob(); out(56, cat(r)); }
    { let r = f57(); let s = clob(); out(57, r.unwrap()()); }
    { let r = f58(); let s = clob(); out(58, r()); }
    { let r = f59(); let s = clob(); out(59, r.unwrap()()); }
    { let r = f60(); let s = clob(); out(60, r.0 + (r.1)()); }
    { let r = f61(); let s = clob(); out(61, r[1]()); }
    { let r = f62(); let s = clob(); out(62, r.is_none() as i32); }
    { let r = f63(); let s = clob(); out(63, r.is_none() as i32); }
    { let r = f64(); let s = clob(); out(64, r.is_none() as i32); }
    { let r = f65(); let s = clob(); out(65, r.is_none() as i32); }
    { let r = f66(); let s = clob(); out(66, r.1); }
    { let r = f67(); let s = clob(); out(67, r.1); }
    { let r = f68(); let s = clob(); out(68, r.1); }
    { let r = f69(); let s = clob(); out(69, *r.unwrap()); }
    { let r = f70(); let s = clob(); out(70, *r.unwrap()); }
    { let r = f71(); let s = clob(); out(71, r.0 * 10 + *r.1); }
    { let r = f72(); let s = clob(); out(72, ***r); }
    { let r = f73(); let s = clob(); out(73, **r); }
    { let r = f74(); let s = clob(); out(74, **r); }
    { let r = f75(); let s = clob(); out(75, **r); }
    { let r = f76(); let s = clob(); out(76, (*r >> 98) as i32); }
    { let r = f77(); let s = clob(); out(77, *r as i32); }
    { let r = f78(); let s = clob(); out(78, *r as i32); }
    { let r = f79(); let s = clob(); out(79, *r as i32); }
    { let r = f80(); let s = clob(); out(80, *r as i32); }
    { let r = f81(); let s = clob(); out(81, *r as i32); }
    { let r = f82(); let s = clob(); out(82, r.a * 1000 + r.b.0 * 100 + r.b.1[0] * 10 + r.b.1[1]); }
    { let r = f83(); let s = clob(); out(83, r.a + r.b.0); }
    { let r = f84(); let s = clob(); out(84, r.a); }
    { let r = f85(); let s = clob(); out(85, r.a); }
    { let r = f86(); let s = clob(); out(86, r.a); }
    { let r = f87(); let s = clob(); out(87, match r { En::B { x } => *x, _ => 0 }); }
    { let r = f88(); let s = clob(); out(88, match r { En::A(x) => *x, _ => 0 }); }
    { let r = f89(); let s = clob(); out(89, *r); }
    { let r = f90(); let s = clob(); out(90, *r); }
    { let r = f91(); let s = clob(); out(91, *r); }
    { let r = f92(); let s = clob(); out(92, *r); }
    { let r = f93(); let s = clob(); out(93, *r); }
    { let r = f94(); let s = clob(); out(94, *r); }
    { let r = f95(); let s = clob(); out(95, *r); }
    { let r = f96(); let s = clob(); out(96, *r); }
    { let r = f97(); let s = clob(); out(97, *r); }
    { let r = f98(); let s = clob(); out(98, *r); }
    { let r = f99(); let s = clob(); out(99, *r); }
    { let r = f100(); let s = clob(); out(100, *r); }
    { let r = f101(); let s = clob(); out(101, *r); }
    { let r = f102(); let s = clob(); out(102, *r); }
    { let r = f103(); let s = clob(); out(103, *r); }
    { let r = f104(); let s = clob(); out(104, *r); }
    { let r = f105(); let s = clob(); out(105, cat(r)); }
    { let r = f106(); let s = clob(); out(106, cat(r)); }
    { let r = f107(); let s = clob(); out(107, *r); }
    { let r = f108(); let s = clob(); out(108, *r); }
    { let r = f109(); let s = clob(); out(109, *r); }
    { let r = f110(); let s = clob(); out(110, *r); }
    { let r = f111(); let s = clob(); out(111, *r); }
    { let r = f112(); let s = clob(); out(112, *r); }
    { let r = f113(); let s = clob(); out(113, *r); }
    { let r = f114(); let s = clob(); out(114, *r); }
    { let r = f115(); let s = clob(); out(115, *r); }  }
