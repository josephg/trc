// The value of a block is a temporary: one that a `let` or the constant itself borrows lives on, and it is no longer the variable.
static LASTS: &u8 = &{ let y = 42u8; y };
static WITHIN: (&[u8; 2], u8) = (&{ let y = [1, 2]; y }, 3);
const LENT: u8 = { let r = &{ let y = 5u8; y }; *r + 1 };
const COPIED: (u8, u8) = { let mut y = 1; let r = &mut { y }; *r = 9; let was = *r; y += 1; (y, was) };
const PASSED: usize = { const fn len(s: &[u8; 3]) -> usize { s.len() } len(&{ let y = [0; 3]; y }) };
const UNSAFE: u8 = { let r = &unsafe { let y = 7u8; y }; *r };
fn main() { println!("{LASTS} {WITHIN:?} {LENT} {COPIED:?} {PASSED} {UNSAFE}"); }
