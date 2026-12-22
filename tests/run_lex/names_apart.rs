// Names that differ in the first letter and the length: these had the same hash (typenum has such), and with it the same meaning.
#![allow(non_upper_case_globals, dead_code)]
type P1000000000 = u8; type U1000000000000 = u32;
const N1000000000: u32 = 1; const U100000000000000: u32 = 2;
fn U10000000000000() -> u32 { 3 } fn P100000000() -> u32 { 4 }
struct S { P1000000000000: u32, N100000000000000: u32 }
fn main() {
    let (P100000000000000, N1000000000000) = (5u32, 6u32);
    let s = S { P1000000000000: 7, N100000000000000: 8 };
    assert!(size_of::<P1000000000>() == 1 && size_of::<U1000000000000>() == 4 && N1000000000 == 1 && U100000000000000 == 2);
    assert!(U10000000000000() == 3 && P100000000() == 4 && P100000000000000 == 5 && N1000000000000 == 6 && s.P1000000000000 == 7 && s.N100000000000000 == 8);
}
