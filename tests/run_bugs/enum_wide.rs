// Casts to i128 and u128 of enums that are not held in registers.
#[derive(Copy, Clone)] #[repr(align(16))] enum A { X = -3, Y = 9 }
#[derive(Copy, Clone)] #[repr(u64)] enum U { M = u64::MAX }
#[derive(Copy, Clone)] enum One { M = -7 }
#[derive(Copy, Clone)] enum Zero { A }
const C: i128 = One::M as i128; const D: u128 = U::M as u128; const F: u128 = A::X as u128;
fn f(a: A, o: One, u: U, z: Zero) -> [bool; 9] {
    let (n, m) = match a { A::X => (-3i128, u128::MAX - 2), A::Y => (9, 9) };
    [a as i128 == n, a as u128 == m, o as i128 == -7, o as u128 == u128::MAX - 6, u as u128 == u64::MAX as u128, u as i128 == u64::MAX as i128, z as i128 == 0, z as u128 == 0, (&o, 1).0.clone() as i128 == -7]
}
fn main() {
    for a in [A::X, A::Y] { for x in f(a, One::M, U::M, Zero::A) { assert!(x); } }
    assert!(C == -7 && D == u64::MAX as u128 && F == u128::MAX - 2);
}
