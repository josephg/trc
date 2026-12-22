// the `any` method cannot be invoked on a trait object
fn num(n: usize) { let _ = n; }
fn main() { let v = [1usize, 2, 3]; let mut a = v.iter(); let it: &mut dyn Iterator<Item = &usize> = &mut a; num(it.map(|x| x * 2).sum::<usize>()); let mut r = 0..4usize; let it: &mut dyn Iterator<Item = usize> = &mut r; for x in it { num(x); } let mut r = 0..4usize; let mut it: &mut dyn Iterator<Item = usize> = &mut r; num(it.nth(1).unwrap()); num(it.any(|x| x == 3) as usize); }
