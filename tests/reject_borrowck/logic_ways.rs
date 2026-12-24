fn main() { let b = std::env::args().count() > 5; let x: i32;
 if b || { x = 1; true } {
  println!("{}", x); //~ used binding `x`
 } }
