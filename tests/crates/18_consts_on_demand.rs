//@ a.rs
pub struct T(pub &'static T, pub [i64; 4]);
pub static S0: T = T(&S1, [0, K0, 0 * 2, 0]); pub const K0: i64 = 1;
pub static S1: T = T(&S8, [1, K1, 1 * 2, S0.1[2]]); pub const K1: i64 = K0 + S0.1[0];
pub static S2: T = T(&S15, [2, K2, 2 * 2, S1.1[2]]); pub const K2: i64 = K1 + S1.1[0];
pub static S3: T = T(&S22, [3, K3, 3 * 2, S2.1[2]]); pub const K3: i64 = K2 + S2.1[0];
pub static S4: T = T(&S29, [4, K4, 4 * 2, S3.1[2]]); pub const K4: i64 = K3 + S3.1[0];
pub static S5: T = T(&S36, [5, K5, 5 * 2, S4.1[2]]); pub const K5: i64 = K4 + S4.1[0];
pub static S6: T = T(&S43, [6, K6, 6 * 2, S5.1[2]]); pub const K6: i64 = K5 + S5.1[0];
pub static S7: T = T(&S50, [7, K7, 7 * 2, S6.1[2]]); pub const K7: i64 = K6 + S6.1[0];
pub static S8: T = T(&S57, [8, K8, 8 * 2, S7.1[2]]); pub const K8: i64 = K7 + S7.1[0];
pub static S9: T = T(&S4, [9, K9, 9 * 2, S8.1[2]]); pub const K9: i64 = K8 + S8.1[0];
pub static S10: T = T(&S11, [10, K10, 10 * 2, S9.1[2]]); pub const K10: i64 = K9 + S9.1[0];
pub static S11: T = T(&S18, [11, K11, 11 * 2, S10.1[2]]); pub const K11: i64 = K10 + S10.1[0];
pub static S12: T = T(&S25, [12, K12, 12 * 2, S11.1[2]]); pub const K12: i64 = K11 + S11.1[0];
pub static S13: T = T(&S32, [13, K13, 13 * 2, S12.1[2]]); pub const K13: i64 = K12 + S12.1[0];
pub static S14: T = T(&S39, [14, K14, 14 * 2, S13.1[2]]); pub const K14: i64 = K13 + S13.1[0];
pub static S15: T = T(&S46, [15, K15, 15 * 2, S14.1[2]]); pub const K15: i64 = K14 + S14.1[0];
pub static S16: T = T(&S53, [16, K16, 16 * 2, S15.1[2]]); pub const K16: i64 = K15 + S15.1[0];
pub static S17: T = T(&S0, [17, K17, 17 * 2, S16.1[2]]); pub const K17: i64 = K16 + S16.1[0];
pub static S18: T = T(&S7, [18, K18, 18 * 2, S17.1[2]]); pub const K18: i64 = K17 + S17.1[0];
pub static S19: T = T(&S14, [19, K19, 19 * 2, S18.1[2]]); pub const K19: i64 = K18 + S18.1[0];
pub static S20: T = T(&S21, [20, K20, 20 * 2, S19.1[2]]); pub const K20: i64 = K19 + S19.1[0];
pub static S21: T = T(&S28, [21, K21, 21 * 2, S20.1[2]]); pub const K21: i64 = K20 + S20.1[0];
pub static S22: T = T(&S35, [22, K22, 22 * 2, S21.1[2]]); pub const K22: i64 = K21 + S21.1[0];
pub static S23: T = T(&S42, [23, K23, 23 * 2, S22.1[2]]); pub const K23: i64 = K22 + S22.1[0];
pub static S24: T = T(&S49, [24, K24, 24 * 2, S23.1[2]]); pub const K24: i64 = K23 + S23.1[0];
pub static S25: T = T(&S56, [25, K25, 25 * 2, S24.1[2]]); pub const K25: i64 = K24 + S24.1[0];
pub static S26: T = T(&S3, [26, K26, 26 * 2, S25.1[2]]); pub const K26: i64 = K25 + S25.1[0];
pub static S27: T = T(&S10, [27, K27, 27 * 2, S26.1[2]]); pub const K27: i64 = K26 + S26.1[0];
pub static S28: T = T(&S17, [28, K28, 28 * 2, S27.1[2]]); pub const K28: i64 = K27 + S27.1[0];
pub static S29: T = T(&S24, [29, K29, 29 * 2, S28.1[2]]); pub const K29: i64 = K28 + S28.1[0];
pub static S30: T = T(&S31, [30, K30, 30 * 2, S29.1[2]]); pub const K30: i64 = K29 + S29.1[0];
pub static S31: T = T(&S38, [31, K31, 31 * 2, S30.1[2]]); pub const K31: i64 = K30 + S30.1[0];
pub static S32: T = T(&S45, [32, K32, 32 * 2, S31.1[2]]); pub const K32: i64 = K31 + S31.1[0];
pub static S33: T = T(&S52, [33, K33, 33 * 2, S32.1[2]]); pub const K33: i64 = K32 + S32.1[0];
pub static S34: T = T(&S59, [34, K34, 34 * 2, S33.1[2]]); pub const K34: i64 = K33 + S33.1[0];
pub static S35: T = T(&S6, [35, K35, 35 * 2, S34.1[2]]); pub const K35: i64 = K34 + S34.1[0];
pub static S36: T = T(&S13, [36, K36, 36 * 2, S35.1[2]]); pub const K36: i64 = K35 + S35.1[0];
pub static S37: T = T(&S20, [37, K37, 37 * 2, S36.1[2]]); pub const K37: i64 = K36 + S36.1[0];
pub static S38: T = T(&S27, [38, K38, 38 * 2, S37.1[2]]); pub const K38: i64 = K37 + S37.1[0];
pub static S39: T = T(&S34, [39, K39, 39 * 2, S38.1[2]]); pub const K39: i64 = K38 + S38.1[0];
pub static S40: T = T(&S41, [40, K40, 40 * 2, S39.1[2]]); pub const K40: i64 = K39 + S39.1[0];
pub static S41: T = T(&S48, [41, K41, 41 * 2, S40.1[2]]); pub const K41: i64 = K40 + S40.1[0];
pub static S42: T = T(&S55, [42, K42, 42 * 2, S41.1[2]]); pub const K42: i64 = K41 + S41.1[0];
pub static S43: T = T(&S2, [43, K43, 43 * 2, S42.1[2]]); pub const K43: i64 = K42 + S42.1[0];
pub static S44: T = T(&S9, [44, K44, 44 * 2, S43.1[2]]); pub const K44: i64 = K43 + S43.1[0];
pub static S45: T = T(&S16, [45, K45, 45 * 2, S44.1[2]]); pub const K45: i64 = K44 + S44.1[0];
pub static S46: T = T(&S23, [46, K46, 46 * 2, S45.1[2]]); pub const K46: i64 = K45 + S45.1[0];
pub static S47: T = T(&S30, [47, K47, 47 * 2, S46.1[2]]); pub const K47: i64 = K46 + S46.1[0];
pub static S48: T = T(&S37, [48, K48, 48 * 2, S47.1[2]]); pub const K48: i64 = K47 + S47.1[0];
pub static S49: T = T(&S44, [49, K49, 49 * 2, S48.1[2]]); pub const K49: i64 = K48 + S48.1[0];
pub static S50: T = T(&S51, [50, K50, 50 * 2, S49.1[2]]); pub const K50: i64 = K49 + S49.1[0];
pub static S51: T = T(&S58, [51, K51, 51 * 2, S50.1[2]]); pub const K51: i64 = K50 + S50.1[0];
pub static S52: T = T(&S5, [52, K52, 52 * 2, S51.1[2]]); pub const K52: i64 = K51 + S51.1[0];
pub static S53: T = T(&S12, [53, K53, 53 * 2, S52.1[2]]); pub const K53: i64 = K52 + S52.1[0];
pub static S54: T = T(&S19, [54, K54, 54 * 2, S53.1[2]]); pub const K54: i64 = K53 + S53.1[0];
pub static S55: T = T(&S26, [55, K55, 55 * 2, S54.1[2]]); pub const K55: i64 = K54 + S54.1[0];
pub static S56: T = T(&S33, [56, K56, 56 * 2, S55.1[2]]); pub const K56: i64 = K55 + S55.1[0];
pub static S57: T = T(&S40, [57, K57, 57 * 2, S56.1[2]]); pub const K57: i64 = K56 + S56.1[0];
pub static S58: T = T(&S47, [58, K58, 58 * 2, S57.1[2]]); pub const K58: i64 = K57 + S57.1[0];
pub static S59: T = T(&S54, [59, K59, 59 * 2, S58.1[2]]); pub const K59: i64 = K58 + S58.1[0];
pub trait N { const V: i64; const W: &'static T = &S3; } impl<X> N for X { const V: i64 = core::mem::size_of::<X>() as i64 + S5.1[1]; }
pub fn g<X>() -> i64 { *prom::<X>() + const { X::V * 2 + X::W.0.1[0] } } fn prom<X>() -> &'static i64 { &(X::V + 1) }
//@ main.rs: a io
use a::N;
fn f0() -> i64 { let l = [0u8; a::S0.1[0] as usize + 1]; let r = const { &a::S0 }; r.0.1[1] + a::g::<[u8; 1]>() + l.len() as i64 + const { a::K59 + a::S0.0.0.1[3] } + a::S0.1[1] + <[u16; 0]>::V }
fn f1() -> i64 { let l = [0u8; a::S1.1[0] as usize + 1]; let r = const { &a::S11 }; r.0.1[1] + a::g::<[u8; 2]>() + l.len() as i64 + const { a::K58 + a::S5.0.0.1[3] } + a::S1.1[1] + <[u16; 1]>::V }
fn f2() -> i64 { let l = [0u8; a::S2.1[0] as usize + 1]; let r = const { &a::S22 }; r.0.1[1] + a::g::<[u8; 3]>() + l.len() as i64 + const { a::K57 + a::S10.0.0.1[3] } + a::S2.1[1] + <[u16; 2]>::V }
fn f3() -> i64 { let l = [0u8; a::S3.1[0] as usize + 1]; let r = const { &a::S33 }; r.0.1[1] + a::g::<[u8; 4]>() + l.len() as i64 + const { a::K56 + a::S15.0.0.1[3] } + a::S3.1[1] + <[u16; 3]>::V }
fn f4() -> i64 { let l = [0u8; a::S4.1[0] as usize + 1]; let r = const { &a::S44 }; r.0.1[1] + a::g::<[u8; 5]>() + l.len() as i64 + const { a::K55 + a::S20.0.0.1[3] } + a::S4.1[1] + <[u16; 4]>::V }
fn f5() -> i64 { let l = [0u8; a::S5.1[0] as usize + 1]; let r = const { &a::S55 }; r.0.1[1] + a::g::<[u8; 6]>() + l.len() as i64 + const { a::K54 + a::S25.0.0.1[3] } + a::S5.1[1] + <[u16; 0]>::V }
fn f6() -> i64 { let l = [0u8; a::S6.1[0] as usize + 1]; let r = const { &a::S6 }; r.0.1[1] + a::g::<[u8; 7]>() + l.len() as i64 + const { a::K53 + a::S30.0.0.1[3] } + a::S6.1[1] + <[u16; 1]>::V }
fn f7() -> i64 { let l = [0u8; a::S7.1[0] as usize + 1]; let r = const { &a::S17 }; r.0.1[1] + a::g::<[u8; 8]>() + l.len() as i64 + const { a::K52 + a::S35.0.0.1[3] } + a::S7.1[1] + <[u16; 2]>::V }
fn f8() -> i64 { let l = [0u8; a::S8.1[0] as usize + 1]; let r = const { &a::S28 }; r.0.1[1] + a::g::<[u8; 9]>() + l.len() as i64 + const { a::K51 + a::S40.0.0.1[3] } + a::S8.1[1] + <[u16; 3]>::V }
fn f9() -> i64 { let l = [0u8; a::S9.1[0] as usize + 1]; let r = const { &a::S39 }; r.0.1[1] + a::g::<[u8; 1]>() + l.len() as i64 + const { a::K50 + a::S45.0.0.1[3] } + a::S9.1[1] + <[u16; 4]>::V }
fn f10() -> i64 { let l = [0u8; a::S10.1[0] as usize + 1]; let r = const { &a::S50 }; r.0.1[1] + a::g::<[u8; 2]>() + l.len() as i64 + const { a::K49 + a::S50.0.0.1[3] } + a::S10.1[1] + <[u16; 0]>::V }
fn f11() -> i64 { let l = [0u8; a::S11.1[0] as usize + 1]; let r = const { &a::S1 }; r.0.1[1] + a::g::<[u8; 3]>() + l.len() as i64 + const { a::K48 + a::S55.0.0.1[3] } + a::S11.1[1] + <[u16; 1]>::V }
fn f12() -> i64 { let l = [0u8; a::S12.1[0] as usize + 1]; let r = const { &a::S12 }; r.0.1[1] + a::g::<[u8; 4]>() + l.len() as i64 + const { a::K47 + a::S0.0.0.1[3] } + a::S12.1[1] + <[u16; 2]>::V }
fn f13() -> i64 { let l = [0u8; a::S13.1[0] as usize + 1]; let r = const { &a::S23 }; r.0.1[1] + a::g::<[u8; 5]>() + l.len() as i64 + const { a::K46 + a::S5.0.0.1[3] } + a::S13.1[1] + <[u16; 3]>::V }
fn f14() -> i64 { let l = [0u8; a::S14.1[0] as usize + 1]; let r = const { &a::S34 }; r.0.1[1] + a::g::<[u8; 6]>() + l.len() as i64 + const { a::K45 + a::S10.0.0.1[3] } + a::S14.1[1] + <[u16; 4]>::V }
fn f15() -> i64 { let l = [0u8; a::S15.1[0] as usize + 1]; let r = const { &a::S45 }; r.0.1[1] + a::g::<[u8; 7]>() + l.len() as i64 + const { a::K44 + a::S15.0.0.1[3] } + a::S15.1[1] + <[u16; 0]>::V }
fn f16() -> i64 { let l = [0u8; a::S16.1[0] as usize + 1]; let r = const { &a::S56 }; r.0.1[1] + a::g::<[u8; 8]>() + l.len() as i64 + const { a::K43 + a::S20.0.0.1[3] } + a::S16.1[1] + <[u16; 1]>::V }
fn f17() -> i64 { let l = [0u8; a::S17.1[0] as usize + 1]; let r = const { &a::S7 }; r.0.1[1] + a::g::<[u8; 9]>() + l.len() as i64 + const { a::K42 + a::S25.0.0.1[3] } + a::S17.1[1] + <[u16; 2]>::V }
fn f18() -> i64 { let l = [0u8; a::S18.1[0] as usize + 1]; let r = const { &a::S18 }; r.0.1[1] + a::g::<[u8; 1]>() + l.len() as i64 + const { a::K41 + a::S30.0.0.1[3] } + a::S18.1[1] + <[u16; 3]>::V }
fn f19() -> i64 { let l = [0u8; a::S19.1[0] as usize + 1]; let r = const { &a::S29 }; r.0.1[1] + a::g::<[u8; 2]>() + l.len() as i64 + const { a::K40 + a::S35.0.0.1[3] } + a::S19.1[1] + <[u16; 4]>::V }
fn f20() -> i64 { let l = [0u8; a::S20.1[0] as usize + 1]; let r = const { &a::S40 }; r.0.1[1] + a::g::<[u8; 3]>() + l.len() as i64 + const { a::K39 + a::S40.0.0.1[3] } + a::S20.1[1] + <[u16; 0]>::V }
fn f21() -> i64 { let l = [0u8; a::S21.1[0] as usize + 1]; let r = const { &a::S51 }; r.0.1[1] + a::g::<[u8; 4]>() + l.len() as i64 + const { a::K38 + a::S45.0.0.1[3] } + a::S21.1[1] + <[u16; 1]>::V }
fn f22() -> i64 { let l = [0u8; a::S22.1[0] as usize + 1]; let r = const { &a::S2 }; r.0.1[1] + a::g::<[u8; 5]>() + l.len() as i64 + const { a::K37 + a::S50.0.0.1[3] } + a::S22.1[1] + <[u16; 2]>::V }
fn f23() -> i64 { let l = [0u8; a::S23.1[0] as usize + 1]; let r = const { &a::S13 }; r.0.1[1] + a::g::<[u8; 6]>() + l.len() as i64 + const { a::K36 + a::S55.0.0.1[3] } + a::S23.1[1] + <[u16; 3]>::V }
fn f24() -> i64 { let l = [0u8; a::S24.1[0] as usize + 1]; let r = const { &a::S24 }; r.0.1[1] + a::g::<[u8; 7]>() + l.len() as i64 + const { a::K35 + a::S0.0.0.1[3] } + a::S24.1[1] + <[u16; 4]>::V }
fn f25() -> i64 { let l = [0u8; a::S25.1[0] as usize + 1]; let r = const { &a::S35 }; r.0.1[1] + a::g::<[u8; 8]>() + l.len() as i64 + const { a::K34 + a::S5.0.0.1[3] } + a::S25.1[1] + <[u16; 0]>::V }
fn f26() -> i64 { let l = [0u8; a::S26.1[0] as usize + 1]; let r = const { &a::S46 }; r.0.1[1] + a::g::<[u8; 9]>() + l.len() as i64 + const { a::K33 + a::S10.0.0.1[3] } + a::S26.1[1] + <[u16; 1]>::V }
fn f27() -> i64 { let l = [0u8; a::S27.1[0] as usize + 1]; let r = const { &a::S57 }; r.0.1[1] + a::g::<[u8; 1]>() + l.len() as i64 + const { a::K32 + a::S15.0.0.1[3] } + a::S27.1[1] + <[u16; 2]>::V }
fn f28() -> i64 { let l = [0u8; a::S28.1[0] as usize + 1]; let r = const { &a::S8 }; r.0.1[1] + a::g::<[u8; 2]>() + l.len() as i64 + const { a::K31 + a::S20.0.0.1[3] } + a::S28.1[1] + <[u16; 3]>::V }
fn f29() -> i64 { let l = [0u8; a::S29.1[0] as usize + 1]; let r = const { &a::S19 }; r.0.1[1] + a::g::<[u8; 3]>() + l.len() as i64 + const { a::K30 + a::S25.0.0.1[3] } + a::S29.1[1] + <[u16; 4]>::V }
fn f30() -> i64 { let l = [0u8; a::S30.1[0] as usize + 1]; let r = const { &a::S30 }; r.0.1[1] + a::g::<[u8; 4]>() + l.len() as i64 + const { a::K29 + a::S30.0.0.1[3] } + a::S30.1[1] + <[u16; 0]>::V }
fn f31() -> i64 { let l = [0u8; a::S31.1[0] as usize + 1]; let r = const { &a::S41 }; r.0.1[1] + a::g::<[u8; 5]>() + l.len() as i64 + const { a::K28 + a::S35.0.0.1[3] } + a::S31.1[1] + <[u16; 1]>::V }
fn f32() -> i64 { let l = [0u8; a::S32.1[0] as usize + 1]; let r = const { &a::S52 }; r.0.1[1] + a::g::<[u8; 6]>() + l.len() as i64 + const { a::K27 + a::S40.0.0.1[3] } + a::S32.1[1] + <[u16; 2]>::V }
fn f33() -> i64 { let l = [0u8; a::S33.1[0] as usize + 1]; let r = const { &a::S3 }; r.0.1[1] + a::g::<[u8; 7]>() + l.len() as i64 + const { a::K26 + a::S45.0.0.1[3] } + a::S33.1[1] + <[u16; 3]>::V }
fn f34() -> i64 { let l = [0u8; a::S34.1[0] as usize + 1]; let r = const { &a::S14 }; r.0.1[1] + a::g::<[u8; 8]>() + l.len() as i64 + const { a::K25 + a::S50.0.0.1[3] } + a::S34.1[1] + <[u16; 4]>::V }
fn f35() -> i64 { let l = [0u8; a::S35.1[0] as usize + 1]; let r = const { &a::S25 }; r.0.1[1] + a::g::<[u8; 9]>() + l.len() as i64 + const { a::K24 + a::S55.0.0.1[3] } + a::S35.1[1] + <[u16; 0]>::V }
fn f36() -> i64 { let l = [0u8; a::S36.1[0] as usize + 1]; let r = const { &a::S36 }; r.0.1[1] + a::g::<[u8; 1]>() + l.len() as i64 + const { a::K23 + a::S0.0.0.1[3] } + a::S36.1[1] + <[u16; 1]>::V }
fn f37() -> i64 { let l = [0u8; a::S37.1[0] as usize + 1]; let r = const { &a::S47 }; r.0.1[1] + a::g::<[u8; 2]>() + l.len() as i64 + const { a::K22 + a::S5.0.0.1[3] } + a::S37.1[1] + <[u16; 2]>::V }
fn f38() -> i64 { let l = [0u8; a::S38.1[0] as usize + 1]; let r = const { &a::S58 }; r.0.1[1] + a::g::<[u8; 3]>() + l.len() as i64 + const { a::K21 + a::S10.0.0.1[3] } + a::S38.1[1] + <[u16; 3]>::V }
fn f39() -> i64 { let l = [0u8; a::S39.1[0] as usize + 1]; let r = const { &a::S9 }; r.0.1[1] + a::g::<[u8; 4]>() + l.len() as i64 + const { a::K20 + a::S15.0.0.1[3] } + a::S39.1[1] + <[u16; 4]>::V }
fn f40() -> i64 { let l = [0u8; a::S40.1[0] as usize + 1]; let r = const { &a::S20 }; r.0.1[1] + a::g::<[u8; 5]>() + l.len() as i64 + const { a::K19 + a::S20.0.0.1[3] } + a::S40.1[1] + <[u16; 0]>::V }
fn f41() -> i64 { let l = [0u8; a::S41.1[0] as usize + 1]; let r = const { &a::S31 }; r.0.1[1] + a::g::<[u8; 6]>() + l.len() as i64 + const { a::K18 + a::S25.0.0.1[3] } + a::S41.1[1] + <[u16; 1]>::V }
fn f42() -> i64 { let l = [0u8; a::S42.1[0] as usize + 1]; let r = const { &a::S42 }; r.0.1[1] + a::g::<[u8; 7]>() + l.len() as i64 + const { a::K17 + a::S30.0.0.1[3] } + a::S42.1[1] + <[u16; 2]>::V }
fn f43() -> i64 { let l = [0u8; a::S43.1[0] as usize + 1]; let r = const { &a::S53 }; r.0.1[1] + a::g::<[u8; 8]>() + l.len() as i64 + const { a::K16 + a::S35.0.0.1[3] } + a::S43.1[1] + <[u16; 3]>::V }
fn f44() -> i64 { let l = [0u8; a::S44.1[0] as usize + 1]; let r = const { &a::S4 }; r.0.1[1] + a::g::<[u8; 9]>() + l.len() as i64 + const { a::K15 + a::S40.0.0.1[3] } + a::S44.1[1] + <[u16; 4]>::V }
fn f45() -> i64 { let l = [0u8; a::S45.1[0] as usize + 1]; let r = const { &a::S15 }; r.0.1[1] + a::g::<[u8; 1]>() + l.len() as i64 + const { a::K14 + a::S45.0.0.1[3] } + a::S45.1[1] + <[u16; 0]>::V }
fn f46() -> i64 { let l = [0u8; a::S46.1[0] as usize + 1]; let r = const { &a::S26 }; r.0.1[1] + a::g::<[u8; 2]>() + l.len() as i64 + const { a::K13 + a::S50.0.0.1[3] } + a::S46.1[1] + <[u16; 1]>::V }
fn f47() -> i64 { let l = [0u8; a::S47.1[0] as usize + 1]; let r = const { &a::S37 }; r.0.1[1] + a::g::<[u8; 3]>() + l.len() as i64 + const { a::K12 + a::S55.0.0.1[3] } + a::S47.1[1] + <[u16; 2]>::V }
fn f48() -> i64 { let l = [0u8; a::S48.1[0] as usize + 1]; let r = const { &a::S48 }; r.0.1[1] + a::g::<[u8; 4]>() + l.len() as i64 + const { a::K11 + a::S0.0.0.1[3] } + a::S48.1[1] + <[u16; 3]>::V }
fn f49() -> i64 { let l = [0u8; a::S49.1[0] as usize + 1]; let r = const { &a::S59 }; r.0.1[1] + a::g::<[u8; 5]>() + l.len() as i64 + const { a::K10 + a::S5.0.0.1[3] } + a::S49.1[1] + <[u16; 4]>::V }
fn f50() -> i64 { let l = [0u8; a::S50.1[0] as usize + 1]; let r = const { &a::S10 }; r.0.1[1] + a::g::<[u8; 6]>() + l.len() as i64 + const { a::K9 + a::S10.0.0.1[3] } + a::S50.1[1] + <[u16; 0]>::V }
fn f51() -> i64 { let l = [0u8; a::S51.1[0] as usize + 1]; let r = const { &a::S21 }; r.0.1[1] + a::g::<[u8; 7]>() + l.len() as i64 + const { a::K8 + a::S15.0.0.1[3] } + a::S51.1[1] + <[u16; 1]>::V }
fn f52() -> i64 { let l = [0u8; a::S52.1[0] as usize + 1]; let r = const { &a::S32 }; r.0.1[1] + a::g::<[u8; 8]>() + l.len() as i64 + const { a::K7 + a::S20.0.0.1[3] } + a::S52.1[1] + <[u16; 2]>::V }
fn f53() -> i64 { let l = [0u8; a::S53.1[0] as usize + 1]; let r = const { &a::S43 }; r.0.1[1] + a::g::<[u8; 9]>() + l.len() as i64 + const { a::K6 + a::S25.0.0.1[3] } + a::S53.1[1] + <[u16; 3]>::V }
fn f54() -> i64 { let l = [0u8; a::S54.1[0] as usize + 1]; let r = const { &a::S54 }; r.0.1[1] + a::g::<[u8; 1]>() + l.len() as i64 + const { a::K5 + a::S30.0.0.1[3] } + a::S54.1[1] + <[u16; 4]>::V }
fn f55() -> i64 { let l = [0u8; a::S55.1[0] as usize + 1]; let r = const { &a::S5 }; r.0.1[1] + a::g::<[u8; 2]>() + l.len() as i64 + const { a::K4 + a::S35.0.0.1[3] } + a::S55.1[1] + <[u16; 0]>::V }
fn f56() -> i64 { let l = [0u8; a::S56.1[0] as usize + 1]; let r = const { &a::S16 }; r.0.1[1] + a::g::<[u8; 3]>() + l.len() as i64 + const { a::K3 + a::S40.0.0.1[3] } + a::S56.1[1] + <[u16; 1]>::V }
fn f57() -> i64 { let l = [0u8; a::S57.1[0] as usize + 1]; let r = const { &a::S27 }; r.0.1[1] + a::g::<[u8; 4]>() + l.len() as i64 + const { a::K2 + a::S45.0.0.1[3] } + a::S57.1[1] + <[u16; 2]>::V }
fn f58() -> i64 { let l = [0u8; a::S58.1[0] as usize + 1]; let r = const { &a::S38 }; r.0.1[1] + a::g::<[u8; 5]>() + l.len() as i64 + const { a::K1 + a::S50.0.0.1[3] } + a::S58.1[1] + <[u16; 3]>::V }
fn f59() -> i64 { let l = [0u8; a::S59.1[0] as usize + 1]; let r = const { &a::S49 }; r.0.1[1] + a::g::<[u8; 6]>() + l.len() as i64 + const { a::K0 + a::S55.0.0.1[3] } + a::S59.1[1] + <[u16; 4]>::V }
fn main() { let mut s = 0;
    s = s * 3 % 1000003 + f0();
    s = s * 3 % 1000003 + f1();
    s = s * 3 % 1000003 + f2();
    s = s * 3 % 1000003 + f3();
    s = s * 3 % 1000003 + f4();
    s = s * 3 % 1000003 + f5();
    s = s * 3 % 1000003 + f6();
    s = s * 3 % 1000003 + f7();
    s = s * 3 % 1000003 + f8();
    s = s * 3 % 1000003 + f9();
    s = s * 3 % 1000003 + f10();
    s = s * 3 % 1000003 + f11();
    s = s * 3 % 1000003 + f12();
    s = s * 3 % 1000003 + f13();
    s = s * 3 % 1000003 + f14();
    s = s * 3 % 1000003 + f15();
    s = s * 3 % 1000003 + f16();
    s = s * 3 % 1000003 + f17();
    s = s * 3 % 1000003 + f18();
    s = s * 3 % 1000003 + f19();
    s = s * 3 % 1000003 + f20();
    s = s * 3 % 1000003 + f21();
    s = s * 3 % 1000003 + f22();
    s = s * 3 % 1000003 + f23();
    s = s * 3 % 1000003 + f24();
    s = s * 3 % 1000003 + f25();
    s = s * 3 % 1000003 + f26();
    s = s * 3 % 1000003 + f27();
    s = s * 3 % 1000003 + f28();
    s = s * 3 % 1000003 + f29();
    s = s * 3 % 1000003 + f30();
    s = s * 3 % 1000003 + f31();
    s = s * 3 % 1000003 + f32();
    s = s * 3 % 1000003 + f33();
    s = s * 3 % 1000003 + f34();
    s = s * 3 % 1000003 + f35();
    s = s * 3 % 1000003 + f36();
    s = s * 3 % 1000003 + f37();
    s = s * 3 % 1000003 + f38();
    s = s * 3 % 1000003 + f39();
    s = s * 3 % 1000003 + f40();
    s = s * 3 % 1000003 + f41();
    s = s * 3 % 1000003 + f42();
    s = s * 3 % 1000003 + f43();
    s = s * 3 % 1000003 + f44();
    s = s * 3 % 1000003 + f45();
    s = s * 3 % 1000003 + f46();
    s = s * 3 % 1000003 + f47();
    s = s * 3 % 1000003 + f48();
    s = s * 3 % 1000003 + f49();
    s = s * 3 % 1000003 + f50();
    s = s * 3 % 1000003 + f51();
    s = s * 3 % 1000003 + f52();
    s = s * 3 % 1000003 + f53();
    s = s * 3 % 1000003 + f54();
    s = s * 3 % 1000003 + f55();
    s = s * 3 % 1000003 + f56();
    s = s * 3 % 1000003 + f57();
    s = s * 3 % 1000003 + f58();
    s = s * 3 % 1000003 + f59();
    io::n(s); }
//@ expected
98357
