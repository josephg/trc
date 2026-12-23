// A value that leaves two blocks out of a box that the outer one frees.
struct D(i32); impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
struct P { a: D, b: D }
static mut N: i32 = 0; fn c() -> bool { unsafe { N += 1; N % 2 == 0 } }
fn f1(mut x: D) { x = ({ let v = Box::new(P { a: D(1), b: D(2) }); { println!("in"); v.a } }); println!("end {}", x.0); }
fn f2(mut x: D) { x = { let v = Box::new(P { a: D(3), b: D(4) }); v.a }; println!("end {}", x.0); }
fn f3(y: D, mut x: D) { x = if c() { y } else { let v = Box::new(P { a: D(5), b: D(6) }); v.a }; println!("end {}", x.0); }
fn f4() -> D { let v = Box::new(P { a: D(7), b: D(8) }); v.a }
fn f5(y: D, mut x: D) { x = (if c() { y } else { let v = Box::new(P { a: D(9), b: D(10) }); ({ println!("in"); v.a }) }); println!("end {}", x.0); }
fn f6(mut x: D) { x = { let v = Box::new((D(11), 1, 2)); { v.0 } }; println!("end {}", x.0); }
fn f7() { let x = { let v = Box::new(P { a: D(3), b: D(4) }); { v.a } }; println!("end {}", x.0); }
fn f8() { let x: P = { let v = Box::new(P { a: D(13), b: D(14) }); { *v } }; println!("end {}", x.a.0); }
fn f9(mut x: P) { x = { let v = Box::new(P { a: D(15), b: D(16) }); { *v } }; println!("end {}", x.a.0); }
fn g1(mut x: P) { x = match c() { true => { let v = Box::new(P { a: D(17), b: D(18) }); { *v } } false => { let v = Box::new(P { a: D(19), b: D(20) }); *v } }; println!("end {}", x.a.0); }
fn main() { f1(D(100)); f2(D(100)); f3(D(100), D(101)); f3(D(100), D(101)); f4(); f5(D(100), D(101)); f5(D(100), D(101)); f6(D(1)); f7(); f8(); f9(P { a: D(1), b: D(2) }); g1(P { a: D(1), b: D(2) }); g1(P { a: D(1), b: D(2) }); }
