#[derive(Debug)] struct D(i32); impl Drop for D { fn drop(&mut self) { print!("~{} ", self.0); } }
fn mk(n: i32) -> D { print!("+{n} "); D(n) }
fn main() {
  let mut a = mk(1); print!("| ");
  [a, _] = [mk(23), mk(24)]; print!("| ");
  (a, _) = (mk(26), &mk(27)); print!("| ");
  (_, a) = (mk(28), mk(29)); print!("| ");
  let b; (b, _) = (mk(30), mk(31)); print!("| "); println!("{a:?} {b:?}");
  { let (_x, _) = (mk(40), &mk(41)); print!("| "); }
  { let (_, _y) = (mk(42), &mk(43)); print!("| "); }
}
