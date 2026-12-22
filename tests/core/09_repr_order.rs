// Discriminants above `i64::MAX`.
#[derive(PartialEq, PartialOrd, Eq, Ord, Clone, Copy)] #[repr(u64)] enum U { A = 1, B = 0x7fff_ffff_ffff_ffff, C = 0x8000_0000_0000_0000, D = u64::MAX }
#[derive(PartialEq, PartialOrd, Clone, Copy)] #[repr(i64)] enum I { A = -1, B = 1 }
fn main() {
    let l = [U::A, U::B, U::C, U::D];
    let mut i = 0;
    while i < 3 { if !(l[i] < l[i + 1]) || l[i] == l[i + 1] || l[i].cmp(&l[i + 1]) != std::cmp::Ordering::Less { panic!(); } i += 1; }
    if I::A > I::B || U::D as u64 != u64::MAX || U::C as i64 != i64::MIN || I::A as u64 != u64::MAX { panic!(); }
    match l[3] { U::D => {} _ => panic!() }
}
