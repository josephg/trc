// Every way to borrow a constant, of many kinds of constant: each fn returns a reference that is read after the stack was used.
#![allow(warnings)]
#[inline(never)] fn clob() -> i32 { let a = [77i32; 64]; let mut s = 0; for i in 0..64 { s += a[i]; } s }
struct P(i32, i32); struct N(i32); struct Q { a: i32, b: (i32, [i32; 2]) } enum En { A(i32), B { x: i32 } } struct Uz; const IX: usize = 1; #[derive(Clone, Copy)] enum Ez { A, B = 9 } type Al = i64; const KEZ: Ez = Ez::B;
const K: i32 = 21; const KP: P = P(22, 23); const KA: [i32; 3] = [24, 25, 26]; const KQ: Q = Q { a: 27, b: (28, [29, 30]) }; const KR: &i32 = &31; const KN: Option<i32> = Some(32); static ST: i32 = 33; const KE: En = En::B { x: 34 };
trait Tr { const C: i32; const D: P = P(41, 42); const F: [i32; 2] = [Self::C, 43]; } impl Tr for u8 { const C: i32 = 44; } impl Tr for u16 { const C: i32 = 45; const D: P = P(46, 47); } struct G<T>(T); impl<T: Tr> G<T> { const X: i32 = T::C + 1; const Y: P = P(T::C, 48); } impl N { const M: i32 = 49; const MM: i32 = -1; const Z: Self = N(50); fn r(&self) -> &i32 { &self.0 } } impl P { fn r(&self) -> &i32 { &self.1 } } impl Q { fn r(&self) -> &i32 { &self.a } }
trait Ar { fn me(&self) -> &Self { self } } impl<T> Ar for T {} macro_rules! m { ($e:expr) => { $e } } macro_rules! mb { ($($t:tt)*) => { { $($t)* } } } const fn cf() -> i32 { 51 }
fn f0() -> &'static i32 { { let r: &[i32] = &[1, 5]; &r[1] } }
fn f1() -> &'static i32 { { let r: &[i32] = &[1, -5]; &r[1] } }
fn f2() -> &'static i32 { &K }
fn f3() -> &'static i32 { &(K) }
fn f4() -> &'static i32 { { let ref x = K; x } }
fn f5() -> &'static i32 { { let (ref x, _) = (K, 1); x } }
fn f6() -> &'static i32 { { let (_, P(_, ref x)) = (1, P(0, K)); x } }
fn f7() -> &'static i32 { { let Some(ref x) = Some(K) else { return &1 }; x } }
fn f8() -> &'static i32 { match (K) { ref x => x } }
fn f9() -> &'static i32 { match (1, K) { (1, ref x) => x, _ => &1 } }
fn f10() -> &'static i32 { if let ref x = (K) { x } else { &1 } }
fn f11() -> &'static i32 { (K).me() }
fn f12() -> &'static i32 { &[K, 1][0] }
fn f13() -> &'static i32 { &P(K, 1).0 }
fn f14() -> &'static i32 { { let &(ref x, _) = &(K, 1); x } }
fn f15() -> &'static i32 { { let (x, _) = &(K, 1); x } }
fn f16() -> &'static i32 { match &(1, Some(K)) { (1, Some(x)) => x, _ => &1 } }
fn f17() -> &'static i32 { *&&K }
fn f18() -> &'static i32 { { let r = &K; r } }
fn f19() -> &'static i32 { { let r = (1, &K); r.1 } }
fn f20() -> &'static i32 { { let r: &[i32] = &[1, K]; &r[1] } }
fn f21() -> &'static i32 { [K, 2].iter().next().unwrap() }
fn f22() -> &'static i32 { Some(K).as_ref().unwrap() }
fn f23() -> &'static i32 { mb!(&K) }
fn f24() -> &'static i32 { Some(&K).unwrap() }
fn f25() -> &'static i32 { std::convert::identity(&K) }
fn f26() -> &'static i32 { { &K } }
fn f27() -> &'static i32 { if K > 3 { &K } else { &1 } }
fn f28() -> &'static i32 { (P(1, 2), &K).1 }
fn f29() -> &'static i32 { &KP.0 }
fn f30() -> &'static i32 { &(KP.0) }
fn f31() -> &'static i32 { { let ref x = KP.0; x } }
fn f32() -> &'static i32 { { let (ref x, _) = (KP.0, 1); x } }
fn f33() -> &'static i32 { { let (_, P(_, ref x)) = (1, P(0, KP.0)); x } }
fn f34() -> &'static i32 { { let Some(ref x) = Some(KP.0) else { return &1 }; x } }
fn f35() -> &'static i32 { match (KP.0) { ref x => x } }
fn f36() -> &'static i32 { match (1, KP.0) { (1, ref x) => x, _ => &1 } }
fn f37() -> &'static i32 { if let ref x = (KP.0) { x } else { &1 } }
fn f38() -> &'static i32 { (KP.0).me() }
fn f39() -> &'static i32 { &[KP.0, 1][0] }
fn f40() -> &'static i32 { &P(KP.0, 1).0 }
fn f41() -> &'static i32 { { let &(ref x, _) = &(KP.0, 1); x } }
fn f42() -> &'static i32 { { let (x, _) = &(KP.0, 1); x } }
fn f43() -> &'static i32 { match &(1, Some(KP.0)) { (1, Some(x)) => x, _ => &1 } }
fn f44() -> &'static i32 { *&&KP.0 }
fn f45() -> &'static i32 { { let r = &KP.0; r } }
fn f46() -> &'static i32 { { let r = (1, &KP.0); r.1 } }
fn f47() -> &'static i32 { { let r: &[i32] = &[1, KP.0]; &r[1] } }
fn f48() -> &'static i32 { [KP.0, 2].iter().next().unwrap() }
fn f49() -> &'static i32 { Some(KP.0).as_ref().unwrap() }
fn f50() -> &'static i32 { mb!(&KP.0) }
fn f51() -> &'static i32 { Some(&KP.0).unwrap() }
fn f52() -> &'static i32 { std::convert::identity(&KP.0) }
fn f53() -> &'static i32 { { &KP.0 } }
fn f54() -> &'static i32 { if K > 3 { &KP.0 } else { &1 } }
fn f55() -> &'static i32 { (P(1, 2), &KP.0).1 }
fn f56() -> &'static i32 { { let r: &[i32] = &[1, KP.1]; &r[1] } }
fn f57() -> &'static i32 { { let r: &[i32] = &[1, KA[1]]; &r[1] } }
fn f58() -> &'static i32 { { let r: &[i32] = &[1, KA[0]]; &r[1] } }
fn f59() -> &'static i32 { { let r: &[i32] = &[1, KQ.b.1[1]]; &r[1] } }
fn f60() -> &'static i32 { { let r: &[i32] = &[1, KQ.b.0]; &r[1] } }
fn f61() -> &'static i32 { { let r: &[i32] = &[1, (5)]; &r[1] } }
fn f62() -> &'static i32 { { let r: &[i32] = &[1, (K)]; &r[1] } }
fn f63() -> &'static i32 { { let r: &[i32] = &[1, (K, 1).0]; &r[1] } }
fn f64() -> &'static i32 { { let r: &[i32] = &[1, (1, K).1]; &r[1] } }
fn f65() -> &'static i32 { { let r: &[i32] = &[1, [1, K][1]]; &r[1] } }
fn f66() -> &'static i32 { { let r: &[i32] = &[1, P(K, 1).0]; &r[1] } }
fn f67() -> &'static i32 { { let r: &[i32] = &[1, P(1, KP.1).1]; &r[1] } }
fn f68() -> &'static i32 { { let r: &[i32] = &[1, Q { a: K, b: (1, [2, 3]) }.a]; &r[1] } }
fn f69() -> &'static i32 { { let r: &[i32] = &[1, Q { a: 1, b: (K, [2, K]) }.b.1[1]]; &r[1] } }
fn f70() -> &'static i32 { { let r: &[i32] = &[1, 1 + K]; &r[1] } }
fn f71() -> &'static i32 { { let r: &[i32] = &[1, (1 + 2)]; &r[1] } }
fn f72() -> &'static i32 { { let r: &[i32] = &[1, (K + 1) * 2]; &r[1] } }
fn f73() -> &'static i32 { { let r: &[i32] = &[1, K as i32]; &r[1] } }
fn f74() -> &'static i32 { { let r: &[i32] = &[1, 7u8 as i32]; &r[1] } }
fn f75() -> &'static i32 { { let r: &[i32] = &[1, <u8 as Tr>::C]; &r[1] } }
fn f76() -> &'static i32 { { let r: &[i32] = &[1, <u8 as Tr>::D.0]; &r[1] } }
fn f77() -> &'static i32 { { let r: &[i32] = &[1, <u16 as Tr>::D.1]; &r[1] } }
fn f78() -> &'static i32 { { let r: &[i32] = &[1, <u8 as Tr>::F[0]]; &r[1] } }
fn f79() -> &'static i32 { { let r: &[i32] = &[1, G::<u8>::X]; &r[1] } }
fn f80() -> &'static i32 { { let r: &[i32] = &[1, G::<u16>::Y.0]; &r[1] } }
fn f81() -> &'static i32 { { let r: &[i32] = &[1, G::<u16>::Y.1]; &r[1] } }
fn f82() -> &'static i32 { { let r: &[i32] = &[1, N::M]; &r[1] } }
fn f83() -> &'static i32 { { let r: &[i32] = &[1, N::Z.0]; &r[1] } }
fn f84() -> &'static i32 { { let r: &[i32] = &[1, { 5 }]; &r[1] } }
fn f85() -> &'static i32 { &{ K } }
fn f86() -> &'static i32 { &({ K }) }
fn f87() -> &'static i32 { { let ref x = { K }; x } }
fn f88() -> &'static i32 { { let (ref x, _) = ({ K }, 1); x } }
fn f89() -> &'static i32 { { let (_, P(_, ref x)) = (1, P(0, { K })); x } }
fn f90() -> &'static i32 { { let Some(ref x) = Some({ K }) else { return &1 }; x } }
fn f91() -> &'static i32 { match ({ K }) { ref x => x } }
fn f92() -> &'static i32 { match (1, { K }) { (1, ref x) => x, _ => &1 } }
fn f93() -> &'static i32 { if let ref x = ({ K }) { x } else { &1 } }
fn f94() -> &'static i32 { ({ K }).me() }
fn f95() -> &'static i32 { &[{ K }, 1][0] }
fn f96() -> &'static i32 { &P({ K }, 1).0 }
fn f97() -> &'static i32 { { let &(ref x, _) = &({ K }, 1); x } }
fn f98() -> &'static i32 { { let (x, _) = &({ K }, 1); x } }
fn f99() -> &'static i32 { match &(1, Some({ K })) { (1, Some(x)) => x, _ => &1 } }
fn f100() -> &'static i32 { *&&{ K } }
fn f101() -> &'static i32 { { let r = &{ K }; r } }
fn f102() -> &'static i32 { { let r = (1, &{ K }); r.1 } }
fn f103() -> &'static i32 { { let r: &[i32] = &[1, { K }]; &r[1] } }
fn f104() -> &'static i32 { [{ K }, 2].iter().next().unwrap() }
fn f105() -> &'static i32 { Some({ K }).as_ref().unwrap() }
fn f106() -> &'static i32 { mb!(&{ K }) }
fn f107() -> &'static i32 { Some(&{ K }).unwrap() }
fn f108() -> &'static i32 { std::convert::identity(&{ K }) }
fn f109() -> &'static i32 { { &{ K } } }
fn f110() -> &'static i32 { if K > 3 { &{ K } } else { &1 } }
fn f111() -> &'static i32 { (P(1, 2), &{ K }).1 }
fn f112() -> &'static i32 { { let r: &[i32] = &[1, { KP.0 }]; &r[1] } }
fn f113() -> &'static i32 { { let r: &[i32] = &[1, { KP }.0]; &r[1] } }
fn f114() -> &'static i32 { { let r: &[i32] = &[1, ({ 5 })]; &r[1] } }
fn f115() -> &'static i32 { { let r: &[i32] = &[1, { { 5 } }]; &r[1] } }
fn f116() -> &'static i32 { { let r: &[i32] = &[1, { KA }[1]]; &r[1] } }
fn f117() -> &'static i32 { { let r: &[i32] = &[1, { (K, 1) }.0]; &r[1] } }
fn f118() -> &'static i32 { { let r: &[i32] = &[1, match 1 { _ => K }]; &r[1] } }
fn f119() -> &'static i32 { { let r: &[i32] = &[1, { 1; 5 }]; &r[1] } }
fn f120() -> &'static i32 { { let r: &[i32] = &[1, unsafe { 5 }]; &r[1] } }
fn f121() -> &'static i32 { { let r: &[i32] = &[1, unsafe { K }]; &r[1] } }
fn f122() -> &'static i32 { { let r: &[i32] = &[1, loop { break 5 }]; &r[1] } }
fn f123() -> &'static i32 { { let r: &[i32] = &[1, const { 5 }]; &r[1] } }
fn f124() -> &'static i32 { { let r: &[i32] = &[1, const { K + 1 }]; &r[1] } }
fn f125() -> &'static i32 { { let r: &[i32] = &[1, const { P(1, 2) }.1]; &r[1] } }
fn f126() -> &'static i32 { { let r: &[i32] = &[1, m!(5)]; &r[1] } }
fn f127() -> &'static i32 { { let r: &[i32] = &[1, m!(K)]; &r[1] } }
fn f128() -> &'static i32 { { let r: &[i32] = &[1, m!(KP).0]; &r[1] } }
fn f129() -> &'static i32 { &m!(K + 1) }
fn f130() -> &'static i32 { &(m!(K + 1)) }
fn f131() -> &'static i32 { { let ref x = m!(K + 1); x } }
fn f132() -> &'static i32 { { let (ref x, _) = (m!(K + 1), 1); x } }
fn f133() -> &'static i32 { { let (_, P(_, ref x)) = (1, P(0, m!(K + 1))); x } }
fn f134() -> &'static i32 { { let Some(ref x) = Some(m!(K + 1)) else { return &1 }; x } }
fn f135() -> &'static i32 { match (m!(K + 1)) { ref x => x } }
fn f136() -> &'static i32 { match (1, m!(K + 1)) { (1, ref x) => x, _ => &1 } }
fn f137() -> &'static i32 { if let ref x = (m!(K + 1)) { x } else { &1 } }
fn f138() -> &'static i32 { (m!(K + 1)).me() }
fn f139() -> &'static i32 { &[m!(K + 1), 1][0] }
fn f140() -> &'static i32 { &P(m!(K + 1), 1).0 }
fn f141() -> &'static i32 { { let &(ref x, _) = &(m!(K + 1), 1); x } }
fn f142() -> &'static i32 { { let (x, _) = &(m!(K + 1), 1); x } }
fn f143() -> &'static i32 { match &(1, Some(m!(K + 1))) { (1, Some(x)) => x, _ => &1 } }
fn f144() -> &'static i32 { *&&m!(K + 1) }
fn f145() -> &'static i32 { { let r = &m!(K + 1); r } }
fn f146() -> &'static i32 { { let r = (1, &m!(K + 1)); r.1 } }
fn f147() -> &'static i32 { { let r: &[i32] = &[1, m!(K + 1)]; &r[1] } }
fn f148() -> &'static i32 { [m!(K + 1), 2].iter().next().unwrap() }
fn f149() -> &'static i32 { Some(m!(K + 1)).as_ref().unwrap() }
fn f150() -> &'static i32 { mb!(&m!(K + 1)) }
fn f151() -> &'static i32 { Some(&m!(K + 1)).unwrap() }
fn f152() -> &'static i32 { std::convert::identity(&m!(K + 1)) }
fn f153() -> &'static i32 { { &m!(K + 1) } }
fn f154() -> &'static i32 { if K > 3 { &m!(K + 1) } else { &1 } }
fn f155() -> &'static i32 { (P(1, 2), &m!(K + 1)).1 }
fn f156() -> &'static i32 { { let r: &[i32] = &[1, mb!(5)]; &r[1] } }
fn f157() -> &'static i32 { { let r: &[i32] = &[1, mb!(K)]; &r[1] } }
fn f158() -> &'static i32 { { let r: &[i32] = &[1, mb!(KP.0)]; &r[1] } }
fn f159() -> &'static i32 { { let r: &[i32] = &[1, std::mem::size_of::<i32>() as i32]; &r[1] } }
fn f160() -> &'static i32 { { let r: &[i32] = &[1, i32::MAX]; &r[1] } }
fn f161() -> &'static i32 { { let r: &[i32] = &[1, u8::MAX as i32]; &r[1] } }
fn f162() -> &'static i32 { { let r: &[i32] = &[1, 1 << 3]; &r[1] } }
fn f163() -> &'static i32 { { let r: &[i32] = &[1, 10 / 2]; &r[1] } }
fn f164() -> &'static i32 { { let r: &[i32] = &[1, 10 / K]; &r[1] } }
fn f165() -> &'static i32 { { let r: &[i32] = &[1, 10 % N::M]; &r[1] } }
fn f166() -> &'static i32 { { let r: &[i32] = &[1, 10 / -2]; &r[1] } }
fn f167() -> &'static i32 { { let r: &[i32] = &[1, 10 / -1]; &r[1] } }
fn f168() -> &'static i32 { { let r: &[i32] = &[1, 10 / N::MM]; &r[1] } }
fn f169() -> &'static i32 { { let r: &[i32] = &[1, 10 / N::MM / 2]; &r[1] } }
fn f170() -> &'static i32 { { let r: &[i32] = &[1, 1 as i64 as i32 * 2]; &r[1] } }
fn f171() -> &'static i32 { { let r: &[i32] = &[1, 10 / 2 / 5]; &r[1] } }
fn f172() -> &'static i32 { { let r: &[i32] = &[1, Ez::B as i32]; &r[1] } }
fn f173() -> &'static i32 { { let r: &[i32] = &[1, Ez::B as i32 + 1]; &r[1] } }
fn f174() -> &'static i32 { { let r: &[i32] = &[1, 1 + Ez::B as i32]; &r[1] } }
fn f175() -> &'static i32 { { let r: &[i32] = &[1, (Ez::B as i32) * 2]; &r[1] } }
fn f176() -> &'static i32 { { let r: &[i32] = &[1, 5 as Al as i32]; &r[1] } }
fn f177() -> &'static i32 { { let r: &[i32] = &[1, i32::max_value()]; &r[1] } }
fn f178() -> &'static i32 { { let r: &[i32] = &[1, std::mem::align_of::<u16>() as i32]; &r[1] } }
fn f179() -> &'static i32 { { let r: &[i32] = &[1, { 5 } + 1]; &r[1] } }
fn f180() -> &'static i32 { { let r: &[i32] = &[1, (1..5).start]; &r[1] } }
fn f181() -> &'static i32 { { let r: &[i32] = &[1, KEZ as i32]; &r[1] } }
fn f182() -> &'static i32 { { let r: &[i32] = &[1, [5; 3][1]]; &r[1] } }
fn f183() -> &'static i32 { { let r: &[i32] = &[1, [7, 8, 9][IX]]; &r[1] } }
fn f184() -> &'static i32 { { let r: &[i32] = &[1, KA[IX]]; &r[1] } }
fn f185() -> &'static i32 { { let r: &[i32] = &[1, [7, (8, 9).1, 10,][IX]]; &r[1] } }
fn f186() -> &'static i32 { { let r: &[i32] = &[1, [7; 3][IX]]; &r[1] } }
fn f187() -> &'static i32 { { let r: &[i32] = &[1, m!([7, 8, 9])[1]]; &r[1] } }
fn f188() -> &'static i32 { { let r: &[i32] = &[1, [[1, 2], [3, 4]][1][0]]; &r[1] } }
fn f189() -> &'static i32 { { let r: &[i32] = &[1, (KA)[1]]; &r[1] } }
fn f190() -> &'static i32 { { let r: &[i32] = &[1, [K; 3][2]]; &r[1] } }
fn f191() -> &'static i32 { { let r: &[i32] = &[1, [KP, KP][1].0]; &r[1] } }
fn f192() -> &'static i32 { { let r: &[i32] = &[1, (KP, 1).0.1]; &r[1] } }
fn f193() -> &'static i32 { { let r: &[i32] = &[1, ("a", 5).1]; &r[1] } }
fn f194() -> &'static i32 { { let r: &[i32] = &[1, 5 | 2]; &r[1] } }
fn f195() -> &'static i32 { { let r: &[i32] = &[1, !5]; &r[1] } }
fn f196<T: Tr>() -> &'static i32 { &T::C }
fn f197<T: Tr>() -> &'static i32 { &(T::C) }
fn f198<T: Tr>() -> &'static i32 { { let ref x = T::C; x } }
fn f199<T: Tr>() -> &'static i32 { { let (ref x, _) = (T::C, 1); x } }
fn f200<T: Tr>() -> &'static i32 { { let (_, P(_, ref x)) = (1, P(0, T::C)); x } }
fn f201<T: Tr>() -> &'static i32 { { let Some(ref x) = Some(T::C) else { return &1 }; x } }
fn f202<T: Tr>() -> &'static i32 { match (T::C) { ref x => x } }
fn f203<T: Tr>() -> &'static i32 { match (1, T::C) { (1, ref x) => x, _ => &1 } }
fn f204<T: Tr>() -> &'static i32 { if let ref x = (T::C) { x } else { &1 } }
fn f205<T: Tr>() -> &'static i32 { (T::C).me() }
fn f206<T: Tr>() -> &'static i32 { &[T::C, 1][0] }
fn f207<T: Tr>() -> &'static i32 { &P(T::C, 1).0 }
fn f208<T: Tr>() -> &'static i32 { { let &(ref x, _) = &(T::C, 1); x } }
fn f209<T: Tr>() -> &'static i32 { { let (x, _) = &(T::C, 1); x } }
fn f210<T: Tr>() -> &'static i32 { match &(1, Some(T::C)) { (1, Some(x)) => x, _ => &1 } }
fn f211<T: Tr>() -> &'static i32 { *&&T::C }
fn f212<T: Tr>() -> &'static i32 { { let r = &T::C; r } }
fn f213<T: Tr>() -> &'static i32 { { let r = (1, &T::C); r.1 } }
fn f214<T: Tr>() -> &'static i32 { { let r: &[i32] = &[1, T::C]; &r[1] } }
fn f215<T: Tr>() -> &'static i32 { [T::C, 2].iter().next().unwrap() }
fn f216<T: Tr>() -> &'static i32 { Some(T::C).as_ref().unwrap() }
fn f217<T: Tr>() -> &'static i32 { mb!(&T::C) }
fn f218<T: Tr>() -> &'static i32 { Some(&T::C).unwrap() }
fn f219<T: Tr>() -> &'static i32 { std::convert::identity(&T::C) }
fn f220<T: Tr>() -> &'static i32 { { &T::C } }
fn f221<T: Tr>() -> &'static i32 { if K > 3 { &T::C } else { &1 } }
fn f222<T: Tr>() -> &'static i32 { (P(1, 2), &T::C).1 }
fn f223<T: Tr>() -> &'static i32 { { let r: &[i32] = &[1, T::D.0]; &r[1] } }
fn f224<T: Tr>() -> &'static i32 { { let r: &[i32] = &[1, T::F[1]]; &r[1] } }
fn f225<T: Tr>() -> &'static i32 { { let r: &[i32] = &[1, T::F[0]]; &r[1] } }
fn f226<T: Tr>() -> &'static i32 { { let r: &[i32] = &[1, T::C + 1]; &r[1] } }
fn f227<T: Tr>() -> &'static i32 { { let r: &[i32] = &[1, (T::C, 1).0]; &r[1] } }
fn f228<T: Tr>() -> &'static i32 { { let r: &[i32] = &[1, P(T::C, 2).0]; &r[1] } }
fn f229<T: Tr>() -> &'static i32 { { let r: &[i32] = &[1, G::<T>::X]; &r[1] } }
fn f230<T: Tr>() -> &'static i32 { &G::<T>::Y.0 }
fn f231<T: Tr>() -> &'static i32 { &(G::<T>::Y.0) }
fn f232<T: Tr>() -> &'static i32 { { let ref x = G::<T>::Y.0; x } }
fn f233<T: Tr>() -> &'static i32 { { let (ref x, _) = (G::<T>::Y.0, 1); x } }
fn f234<T: Tr>() -> &'static i32 { { let (_, P(_, ref x)) = (1, P(0, G::<T>::Y.0)); x } }
fn f235<T: Tr>() -> &'static i32 { { let Some(ref x) = Some(G::<T>::Y.0) else { return &1 }; x } }
fn f236<T: Tr>() -> &'static i32 { match (G::<T>::Y.0) { ref x => x } }
fn f237<T: Tr>() -> &'static i32 { match (1, G::<T>::Y.0) { (1, ref x) => x, _ => &1 } }
fn f238<T: Tr>() -> &'static i32 { if let ref x = (G::<T>::Y.0) { x } else { &1 } }
fn f239<T: Tr>() -> &'static i32 { (G::<T>::Y.0).me() }
fn f240<T: Tr>() -> &'static i32 { &[G::<T>::Y.0, 1][0] }
fn f241<T: Tr>() -> &'static i32 { &P(G::<T>::Y.0, 1).0 }
fn f242<T: Tr>() -> &'static i32 { { let &(ref x, _) = &(G::<T>::Y.0, 1); x } }
fn f243<T: Tr>() -> &'static i32 { { let (x, _) = &(G::<T>::Y.0, 1); x } }
fn f244<T: Tr>() -> &'static i32 { match &(1, Some(G::<T>::Y.0)) { (1, Some(x)) => x, _ => &1 } }
fn f245<T: Tr>() -> &'static i32 { *&&G::<T>::Y.0 }
fn f246<T: Tr>() -> &'static i32 { { let r = &G::<T>::Y.0; r } }
fn f247<T: Tr>() -> &'static i32 { { let r = (1, &G::<T>::Y.0); r.1 } }
fn f248<T: Tr>() -> &'static i32 { { let r: &[i32] = &[1, G::<T>::Y.0]; &r[1] } }
fn f249<T: Tr>() -> &'static i32 { [G::<T>::Y.0, 2].iter().next().unwrap() }
fn f250<T: Tr>() -> &'static i32 { Some(G::<T>::Y.0).as_ref().unwrap() }
fn f251<T: Tr>() -> &'static i32 { mb!(&G::<T>::Y.0) }
fn f252<T: Tr>() -> &'static i32 { Some(&G::<T>::Y.0).unwrap() }
fn f253<T: Tr>() -> &'static i32 { std::convert::identity(&G::<T>::Y.0) }
fn f254<T: Tr>() -> &'static i32 { { &G::<T>::Y.0 } }
fn f255<T: Tr>() -> &'static i32 { if K > 3 { &G::<T>::Y.0 } else { &1 } }
fn f256<T: Tr>() -> &'static i32 { (P(1, 2), &G::<T>::Y.0).1 }
fn f257<T: Tr>() -> &'static i32 { { let r: &[i32] = &[1, [T::C; 2][1]]; &r[1] } }
fn f258<T: Tr>() -> &'static i32 { { let r: &[i32] = &[1, { T::C }]; &r[1] } }
fn f259<T: Tr>() -> &'static i32 { { let r: &[i32] = &[1, m!(T::C)]; &r[1] } }
fn f260<T: Tr>() -> &'static i32 { { let r: &[i32] = &[1, mb!(T::C)]; &r[1] } }
fn f261<T: Tr>() -> &'static i32 { { let r: &[i32] = &[1, const { T::C }]; &r[1] } }
fn f262<T: Tr>() -> &'static i32 { { let r: &[i32] = &[1, const { T::C + 1 }]; &r[1] } }
fn f263<T: Tr>() -> &'static i32 { { let r: &[i32] = &[1, const { P(T::C, 1) }.0]; &r[1] } }
extern "C" { fn putchar(c: i32) -> i32; } fn num(n: i64) { unsafe { if n < 0 { putchar(45); return num(-n); } if n > 9 { num(n / 10); } putchar(48 + (n % 10) as i32); } } fn out(i: i32, x: i32) { num(i as i64); unsafe { putchar(32); } num(x as i64); unsafe { putchar(10); } }
fn main() {

    { let r = f0(); let s = clob(); out(0, *r); }
    { let r = f1(); let s = clob(); out(1, *r); }
    { let r = f2(); let s = clob(); out(2, *r); }
    { let r = f3(); let s = clob(); out(3, *r); }
    { let r = f4(); let s = clob(); out(4, *r); }
    { let r = f5(); let s = clob(); out(5, *r); }
    { let r = f6(); let s = clob(); out(6, *r); }
    { let r = f7(); let s = clob(); out(7, *r); }
    { let r = f8(); let s = clob(); out(8, *r); }
    { let r = f9(); let s = clob(); out(9, *r); }
    { let r = f10(); let s = clob(); out(10, *r); }
    { let r = f11(); let s = clob(); out(11, *r); }
    { let r = f12(); let s = clob(); out(12, *r); }
    { let r = f13(); let s = clob(); out(13, *r); }
    { let r = f14(); let s = clob(); out(14, *r); }
    { let r = f15(); let s = clob(); out(15, *r); }
    { let r = f16(); let s = clob(); out(16, *r); }
    { let r = f17(); let s = clob(); out(17, *r); }
    { let r = f18(); let s = clob(); out(18, *r); }
    { let r = f19(); let s = clob(); out(19, *r); }
    { let r = f20(); let s = clob(); out(20, *r); }
    { let r = f21(); let s = clob(); out(21, *r); }
    { let r = f22(); let s = clob(); out(22, *r); }
    { let r = f23(); let s = clob(); out(23, *r); }
    { let r = f24(); let s = clob(); out(24, *r); }
    { let r = f25(); let s = clob(); out(25, *r); }
    { let r = f26(); let s = clob(); out(26, *r); }
    { let r = f27(); let s = clob(); out(27, *r); }
    { let r = f28(); let s = clob(); out(28, *r); }
    { let r = f29(); let s = clob(); out(29, *r); }
    { let r = f30(); let s = clob(); out(30, *r); }
    { let r = f31(); let s = clob(); out(31, *r); }
    { let r = f32(); let s = clob(); out(32, *r); }
    { let r = f33(); let s = clob(); out(33, *r); }
    { let r = f34(); let s = clob(); out(34, *r); }
    { let r = f35(); let s = clob(); out(35, *r); }
    { let r = f36(); let s = clob(); out(36, *r); }
    { let r = f37(); let s = clob(); out(37, *r); }
    { let r = f38(); let s = clob(); out(38, *r); }
    { let r = f39(); let s = clob(); out(39, *r); }
    { let r = f40(); let s = clob(); out(40, *r); }
    { let r = f41(); let s = clob(); out(41, *r); }
    { let r = f42(); let s = clob(); out(42, *r); }
    { let r = f43(); let s = clob(); out(43, *r); }
    { let r = f44(); let s = clob(); out(44, *r); }
    { let r = f45(); let s = clob(); out(45, *r); }
    { let r = f46(); let s = clob(); out(46, *r); }
    { let r = f47(); let s = clob(); out(47, *r); }
    { let r = f48(); let s = clob(); out(48, *r); }
    { let r = f49(); let s = clob(); out(49, *r); }
    { let r = f50(); let s = clob(); out(50, *r); }
    { let r = f51(); let s = clob(); out(51, *r); }
    { let r = f52(); let s = clob(); out(52, *r); }
    { let r = f53(); let s = clob(); out(53, *r); }
    { let r = f54(); let s = clob(); out(54, *r); }
    { let r = f55(); let s = clob(); out(55, *r); }
    { let r = f56(); let s = clob(); out(56, *r); }
    { let r = f57(); let s = clob(); out(57, *r); }
    { let r = f58(); let s = clob(); out(58, *r); }
    { let r = f59(); let s = clob(); out(59, *r); }
    { let r = f60(); let s = clob(); out(60, *r); }
    { let r = f61(); let s = clob(); out(61, *r); }
    { let r = f62(); let s = clob(); out(62, *r); }
    { let r = f63(); let s = clob(); out(63, *r); }
    { let r = f64(); let s = clob(); out(64, *r); }
    { let r = f65(); let s = clob(); out(65, *r); }
    { let r = f66(); let s = clob(); out(66, *r); }
    { let r = f67(); let s = clob(); out(67, *r); }
    { let r = f68(); let s = clob(); out(68, *r); }
    { let r = f69(); let s = clob(); out(69, *r); }
    { let r = f70(); let s = clob(); out(70, *r); }
    { let r = f71(); let s = clob(); out(71, *r); }
    { let r = f72(); let s = clob(); out(72, *r); }
    { let r = f73(); let s = clob(); out(73, *r); }
    { let r = f74(); let s = clob(); out(74, *r); }
    { let r = f75(); let s = clob(); out(75, *r); }
    { let r = f76(); let s = clob(); out(76, *r); }
    { let r = f77(); let s = clob(); out(77, *r); }
    { let r = f78(); let s = clob(); out(78, *r); }
    { let r = f79(); let s = clob(); out(79, *r); }
    { let r = f80(); let s = clob(); out(80, *r); }
    { let r = f81(); let s = clob(); out(81, *r); }
    { let r = f82(); let s = clob(); out(82, *r); }
    { let r = f83(); let s = clob(); out(83, *r); }
    { let r = f84(); let s = clob(); out(84, *r); }
    { let r = f85(); let s = clob(); out(85, *r); }
    { let r = f86(); let s = clob(); out(86, *r); }
    { let r = f87(); let s = clob(); out(87, *r); }
    { let r = f88(); let s = clob(); out(88, *r); }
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
    { let r = f105(); let s = clob(); out(105, *r); }
    { let r = f106(); let s = clob(); out(106, *r); }
    { let r = f107(); let s = clob(); out(107, *r); }
    { let r = f108(); let s = clob(); out(108, *r); }
    { let r = f109(); let s = clob(); out(109, *r); }
    { let r = f110(); let s = clob(); out(110, *r); }
    { let r = f111(); let s = clob(); out(111, *r); }
    { let r = f112(); let s = clob(); out(112, *r); }
    { let r = f113(); let s = clob(); out(113, *r); }
    { let r = f114(); let s = clob(); out(114, *r); }
    { let r = f115(); let s = clob(); out(115, *r); }
    { let r = f116(); let s = clob(); out(116, *r); }
    { let r = f117(); let s = clob(); out(117, *r); }
    { let r = f118(); let s = clob(); out(118, *r); }
    { let r = f119(); let s = clob(); out(119, *r); }
    { let r = f120(); let s = clob(); out(120, *r); }
    { let r = f121(); let s = clob(); out(121, *r); }
    { let r = f122(); let s = clob(); out(122, *r); }
    { let r = f123(); let s = clob(); out(123, *r); }
    { let r = f124(); let s = clob(); out(124, *r); }
    { let r = f125(); let s = clob(); out(125, *r); }
    { let r = f126(); let s = clob(); out(126, *r); }
    { let r = f127(); let s = clob(); out(127, *r); }
    { let r = f128(); let s = clob(); out(128, *r); }
    { let r = f129(); let s = clob(); out(129, *r); }
    { let r = f130(); let s = clob(); out(130, *r); }
    { let r = f131(); let s = clob(); out(131, *r); }
    { let r = f132(); let s = clob(); out(132, *r); }
    { let r = f133(); let s = clob(); out(133, *r); }
    { let r = f134(); let s = clob(); out(134, *r); }
    { let r = f135(); let s = clob(); out(135, *r); }
    { let r = f136(); let s = clob(); out(136, *r); }
    { let r = f137(); let s = clob(); out(137, *r); }
    { let r = f138(); let s = clob(); out(138, *r); }
    { let r = f139(); let s = clob(); out(139, *r); }
    { let r = f140(); let s = clob(); out(140, *r); }
    { let r = f141(); let s = clob(); out(141, *r); }
    { let r = f142(); let s = clob(); out(142, *r); }
    { let r = f143(); let s = clob(); out(143, *r); }
    { let r = f144(); let s = clob(); out(144, *r); }
    { let r = f145(); let s = clob(); out(145, *r); }
    { let r = f146(); let s = clob(); out(146, *r); }
    { let r = f147(); let s = clob(); out(147, *r); }
    { let r = f148(); let s = clob(); out(148, *r); }
    { let r = f149(); let s = clob(); out(149, *r); }
    { let r = f150(); let s = clob(); out(150, *r); }
    { let r = f151(); let s = clob(); out(151, *r); }
    { let r = f152(); let s = clob(); out(152, *r); }
    { let r = f153(); let s = clob(); out(153, *r); }
    { let r = f154(); let s = clob(); out(154, *r); }
    { let r = f155(); let s = clob(); out(155, *r); }
    { let r = f156(); let s = clob(); out(156, *r); }
    { let r = f157(); let s = clob(); out(157, *r); }
    { let r = f158(); let s = clob(); out(158, *r); }
    { let r = f159(); let s = clob(); out(159, *r); }
    { let r = f160(); let s = clob(); out(160, *r); }
    { let r = f161(); let s = clob(); out(161, *r); }
    { let r = f162(); let s = clob(); out(162, *r); }
    { let r = f163(); let s = clob(); out(163, *r); }
    { let r = f164(); let s = clob(); out(164, *r); }
    { let r = f165(); let s = clob(); out(165, *r); }
    { let r = f166(); let s = clob(); out(166, *r); }
    { let r = f167(); let s = clob(); out(167, *r); }
    { let r = f168(); let s = clob(); out(168, *r); }
    { let r = f169(); let s = clob(); out(169, *r); }
    { let r = f170(); let s = clob(); out(170, *r); }
    { let r = f171(); let s = clob(); out(171, *r); }
    { let r = f172(); let s = clob(); out(172, *r); }
    { let r = f173(); let s = clob(); out(173, *r); }
    { let r = f174(); let s = clob(); out(174, *r); }
    { let r = f175(); let s = clob(); out(175, *r); }
    { let r = f176(); let s = clob(); out(176, *r); }
    { let r = f177(); let s = clob(); out(177, *r); }
    { let r = f178(); let s = clob(); out(178, *r); }
    { let r = f179(); let s = clob(); out(179, *r); }
    { let r = f180(); let s = clob(); out(180, *r); }
    { let r = f181(); let s = clob(); out(181, *r); }
    { let r = f182(); let s = clob(); out(182, *r); }
    { let r = f183(); let s = clob(); out(183, *r); }
    { let r = f184(); let s = clob(); out(184, *r); }
    { let r = f185(); let s = clob(); out(185, *r); }
    { let r = f186(); let s = clob(); out(186, *r); }
    { let r = f187(); let s = clob(); out(187, *r); }
    { let r = f188(); let s = clob(); out(188, *r); }
    { let r = f189(); let s = clob(); out(189, *r); }
    { let r = f190(); let s = clob(); out(190, *r); }
    { let r = f191(); let s = clob(); out(191, *r); }
    { let r = f192(); let s = clob(); out(192, *r); }
    { let r = f193(); let s = clob(); out(193, *r); }
    { let r = f194(); let s = clob(); out(194, *r); }
    { let r = f195(); let s = clob(); out(195, *r); }
    { let r = f196::<u8>(); let s = clob(); let r2 = f196::<u16>(); let t = clob(); out(196, *r); out(196, *r2); }
    { let r = f197::<u8>(); let s = clob(); let r2 = f197::<u16>(); let t = clob(); out(197, *r); out(197, *r2); }
    { let r = f198::<u8>(); let s = clob(); let r2 = f198::<u16>(); let t = clob(); out(198, *r); out(198, *r2); }
    { let r = f199::<u8>(); let s = clob(); let r2 = f199::<u16>(); let t = clob(); out(199, *r); out(199, *r2); }
    { let r = f200::<u8>(); let s = clob(); let r2 = f200::<u16>(); let t = clob(); out(200, *r); out(200, *r2); }
    { let r = f201::<u8>(); let s = clob(); let r2 = f201::<u16>(); let t = clob(); out(201, *r); out(201, *r2); }
    { let r = f202::<u8>(); let s = clob(); let r2 = f202::<u16>(); let t = clob(); out(202, *r); out(202, *r2); }
    { let r = f203::<u8>(); let s = clob(); let r2 = f203::<u16>(); let t = clob(); out(203, *r); out(203, *r2); }
    { let r = f204::<u8>(); let s = clob(); let r2 = f204::<u16>(); let t = clob(); out(204, *r); out(204, *r2); }
    { let r = f205::<u8>(); let s = clob(); let r2 = f205::<u16>(); let t = clob(); out(205, *r); out(205, *r2); }
    { let r = f206::<u8>(); let s = clob(); let r2 = f206::<u16>(); let t = clob(); out(206, *r); out(206, *r2); }
    { let r = f207::<u8>(); let s = clob(); let r2 = f207::<u16>(); let t = clob(); out(207, *r); out(207, *r2); }
    { let r = f208::<u8>(); let s = clob(); let r2 = f208::<u16>(); let t = clob(); out(208, *r); out(208, *r2); }
    { let r = f209::<u8>(); let s = clob(); let r2 = f209::<u16>(); let t = clob(); out(209, *r); out(209, *r2); }
    { let r = f210::<u8>(); let s = clob(); let r2 = f210::<u16>(); let t = clob(); out(210, *r); out(210, *r2); }
    { let r = f211::<u8>(); let s = clob(); let r2 = f211::<u16>(); let t = clob(); out(211, *r); out(211, *r2); }
    { let r = f212::<u8>(); let s = clob(); let r2 = f212::<u16>(); let t = clob(); out(212, *r); out(212, *r2); }
    { let r = f213::<u8>(); let s = clob(); let r2 = f213::<u16>(); let t = clob(); out(213, *r); out(213, *r2); }
    { let r = f214::<u8>(); let s = clob(); let r2 = f214::<u16>(); let t = clob(); out(214, *r); out(214, *r2); }
    { let r = f215::<u8>(); let s = clob(); let r2 = f215::<u16>(); let t = clob(); out(215, *r); out(215, *r2); }
    { let r = f216::<u8>(); let s = clob(); let r2 = f216::<u16>(); let t = clob(); out(216, *r); out(216, *r2); }
    { let r = f217::<u8>(); let s = clob(); let r2 = f217::<u16>(); let t = clob(); out(217, *r); out(217, *r2); }
    { let r = f218::<u8>(); let s = clob(); let r2 = f218::<u16>(); let t = clob(); out(218, *r); out(218, *r2); }
    { let r = f219::<u8>(); let s = clob(); let r2 = f219::<u16>(); let t = clob(); out(219, *r); out(219, *r2); }
    { let r = f220::<u8>(); let s = clob(); let r2 = f220::<u16>(); let t = clob(); out(220, *r); out(220, *r2); }
    { let r = f221::<u8>(); let s = clob(); let r2 = f221::<u16>(); let t = clob(); out(221, *r); out(221, *r2); }
    { let r = f222::<u8>(); let s = clob(); let r2 = f222::<u16>(); let t = clob(); out(222, *r); out(222, *r2); }
    { let r = f223::<u8>(); let s = clob(); let r2 = f223::<u16>(); let t = clob(); out(223, *r); out(223, *r2); }
    { let r = f224::<u8>(); let s = clob(); let r2 = f224::<u16>(); let t = clob(); out(224, *r); out(224, *r2); }
    { let r = f225::<u8>(); let s = clob(); let r2 = f225::<u16>(); let t = clob(); out(225, *r); out(225, *r2); }
    { let r = f226::<u8>(); let s = clob(); let r2 = f226::<u16>(); let t = clob(); out(226, *r); out(226, *r2); }
    { let r = f227::<u8>(); let s = clob(); let r2 = f227::<u16>(); let t = clob(); out(227, *r); out(227, *r2); }
    { let r = f228::<u8>(); let s = clob(); let r2 = f228::<u16>(); let t = clob(); out(228, *r); out(228, *r2); }
    { let r = f229::<u8>(); let s = clob(); let r2 = f229::<u16>(); let t = clob(); out(229, *r); out(229, *r2); }
    { let r = f230::<u8>(); let s = clob(); let r2 = f230::<u16>(); let t = clob(); out(230, *r); out(230, *r2); }
    { let r = f231::<u8>(); let s = clob(); let r2 = f231::<u16>(); let t = clob(); out(231, *r); out(231, *r2); }
    { let r = f232::<u8>(); let s = clob(); let r2 = f232::<u16>(); let t = clob(); out(232, *r); out(232, *r2); }
    { let r = f233::<u8>(); let s = clob(); let r2 = f233::<u16>(); let t = clob(); out(233, *r); out(233, *r2); }
    { let r = f234::<u8>(); let s = clob(); let r2 = f234::<u16>(); let t = clob(); out(234, *r); out(234, *r2); }
    { let r = f235::<u8>(); let s = clob(); let r2 = f235::<u16>(); let t = clob(); out(235, *r); out(235, *r2); }
    { let r = f236::<u8>(); let s = clob(); let r2 = f236::<u16>(); let t = clob(); out(236, *r); out(236, *r2); }
    { let r = f237::<u8>(); let s = clob(); let r2 = f237::<u16>(); let t = clob(); out(237, *r); out(237, *r2); }
    { let r = f238::<u8>(); let s = clob(); let r2 = f238::<u16>(); let t = clob(); out(238, *r); out(238, *r2); }
    { let r = f239::<u8>(); let s = clob(); let r2 = f239::<u16>(); let t = clob(); out(239, *r); out(239, *r2); }
    { let r = f240::<u8>(); let s = clob(); let r2 = f240::<u16>(); let t = clob(); out(240, *r); out(240, *r2); }
    { let r = f241::<u8>(); let s = clob(); let r2 = f241::<u16>(); let t = clob(); out(241, *r); out(241, *r2); }
    { let r = f242::<u8>(); let s = clob(); let r2 = f242::<u16>(); let t = clob(); out(242, *r); out(242, *r2); }
    { let r = f243::<u8>(); let s = clob(); let r2 = f243::<u16>(); let t = clob(); out(243, *r); out(243, *r2); }
    { let r = f244::<u8>(); let s = clob(); let r2 = f244::<u16>(); let t = clob(); out(244, *r); out(244, *r2); }
    { let r = f245::<u8>(); let s = clob(); let r2 = f245::<u16>(); let t = clob(); out(245, *r); out(245, *r2); }
    { let r = f246::<u8>(); let s = clob(); let r2 = f246::<u16>(); let t = clob(); out(246, *r); out(246, *r2); }
    { let r = f247::<u8>(); let s = clob(); let r2 = f247::<u16>(); let t = clob(); out(247, *r); out(247, *r2); }
    { let r = f248::<u8>(); let s = clob(); let r2 = f248::<u16>(); let t = clob(); out(248, *r); out(248, *r2); }
    { let r = f249::<u8>(); let s = clob(); let r2 = f249::<u16>(); let t = clob(); out(249, *r); out(249, *r2); }
    { let r = f250::<u8>(); let s = clob(); let r2 = f250::<u16>(); let t = clob(); out(250, *r); out(250, *r2); }
    { let r = f251::<u8>(); let s = clob(); let r2 = f251::<u16>(); let t = clob(); out(251, *r); out(251, *r2); }
    { let r = f252::<u8>(); let s = clob(); let r2 = f252::<u16>(); let t = clob(); out(252, *r); out(252, *r2); }
    { let r = f253::<u8>(); let s = clob(); let r2 = f253::<u16>(); let t = clob(); out(253, *r); out(253, *r2); }
    { let r = f254::<u8>(); let s = clob(); let r2 = f254::<u16>(); let t = clob(); out(254, *r); out(254, *r2); }
    { let r = f255::<u8>(); let s = clob(); let r2 = f255::<u16>(); let t = clob(); out(255, *r); out(255, *r2); }
    { let r = f256::<u8>(); let s = clob(); let r2 = f256::<u16>(); let t = clob(); out(256, *r); out(256, *r2); }
    { let r = f257::<u8>(); let s = clob(); let r2 = f257::<u16>(); let t = clob(); out(257, *r); out(257, *r2); }
    { let r = f258::<u8>(); let s = clob(); let r2 = f258::<u16>(); let t = clob(); out(258, *r); out(258, *r2); }
    { let r = f259::<u8>(); let s = clob(); let r2 = f259::<u16>(); let t = clob(); out(259, *r); out(259, *r2); }
    { let r = f260::<u8>(); let s = clob(); let r2 = f260::<u16>(); let t = clob(); out(260, *r); out(260, *r2); }
    { let r = f261::<u8>(); let s = clob(); let r2 = f261::<u16>(); let t = clob(); out(261, *r); out(261, *r2); }
    { let r = f262::<u8>(); let s = clob(); let r2 = f262::<u16>(); let t = clob(); out(262, *r); out(262, *r2); }
    { let r = f263::<u8>(); let s = clob(); let r2 = f263::<u16>(); let t = clob(); out(263, *r); out(263, *r2); } }
