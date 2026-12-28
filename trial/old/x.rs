fn f(t: (u8, u8)) -> u8 { let mut k = 0usize; let mut x; let r; 'o: { loop { if k == 1 { x = t.1; } else { x = t.0; } if x > 2 { break; } if k == 0 { k = 1; continue; } r = 0; break 'o; } r = x; } r }
fn main() { println!("{} {} {}", f((1, 5)), f((3, 1)), f((1, 1))); }
