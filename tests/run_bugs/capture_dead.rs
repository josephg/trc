// A closure captures what its unreachable code uses, by value if it moves it there.
struct D(i32); impl Drop for D { fn drop(&mut self) { print!("d{} ", self.0); } }
struct P { a: D, b: D }
fn t1() { let v = P { a: D(1), b: D(2) }; { let f = move || -> P { if (false || return P { a: D(3), b: D(4) }) { } v }; let _r = f(); print!("called "); } print!("t1"); }
fn t2() { let v = P { a: D(1), b: D(2) }; { let f = move || -> P { if false || return P { a: D(3), b: D(4) } { } v }; let _r = f(); print!("called "); } print!("t2"); }
fn t3() { let v = P { a: D(1), b: D(2) }; { let f = move || -> P { return P { a: D(3), b: D(4) }; v }; let _r = f(); print!("called "); } print!("t3"); }
fn t4() { let v = P { a: D(1), b: D(2) }; { let f = move || -> P { if false || return P { a: D(3), b: D(4) } { let x = D(9); } else { let (true, y) = (true, D(5)) else { return P { a: D(6), b: D(7) } }; } v }; let _r = f(); print!("called "); } print!("t4"); }
fn t5() { let v = P { a: D(1), b: D(2) }; { let f = || -> P { if false || return P { a: D(3), b: D(4) } { } v }; let _r = f(); print!("called "); } print!("t5"); }
fn t6() { let v = P { a: D(1), b: D(2) }; { let f = move || -> D { if false || return D(3) { } v.b }; let _r = f(); print!("called "); } print!("t6"); }
fn t7() { let v = P { a: D(1), b: D(2) }; { let f = move || -> i32 { if false || return 3 { } let P { a, .. } = v; 1 }; let _r = f(); print!("called "); } print!("t7"); }
fn t8() { let v = P { a: D(1), b: D(2) }; { let f = move || -> P { if (false || return *Box::new(P { a: D(3), b: D(4) })) { } v }; let _r = f(); print!("called "); } print!("t8"); }
fn t9() { match Some(P { a: D(1), b: D(2) }) { Some(v) if v.a.0 > 0 => { let r = &{ let f = move || -> P { return P { a: D(3), b: D(4) }; v }; f() }; print!("called{} ", r.a.0); } _ => {} } print!("t9"); }
fn t10() { match Some(P { a: D(1), b: D(2) }) { Some(v) => { let r = &{ let f = move || -> P { return P { a: D(3), b: D(4) }; v }; f() }; print!("called{} ", r.a.0); } _ => {} } print!("t10"); }
fn t11() { let v = P { a: D(1), b: D(2) }; { let r = &{ let f = move || -> P { return P { a: D(3), b: D(4) }; v }; f() }; print!("called{} ", r.a.0); } print!("t11"); }
fn t12() { let v = P { a: D(1), b: D(2) }; { let r = &{ let f = move || -> P { if false { return P { a: D(3), b: D(4) }; } v }; f() }; print!("called{} ", r.a.0); } print!("t12"); }
fn t13() { let v = P { a: D(1), b: D(2) }; { let r = &{ let f = move || -> P { v }; f() }; print!("called{} ", r.a.0); } print!("t13"); }
fn main() { t1(); println!(); t2(); println!(); t3(); println!(); t4(); println!(); t5(); println!(); t6(); println!(); t7(); println!(); t8(); println!(); t9(); println!(); t10(); println!(); t11(); println!(); t12(); println!(); t13(); println!(); t15(); println!(); t16(); println!(); }
fn t15() { let (v, n) = (P { a: D(1), b: D(2) }, 4); let f = move |x: i32| -> (P, i32) { if x > 0 { return (P { a: D(3), b: D(4) }, 1); } else { return (P { a: D(5), b: D(6) }, 2); } (v, n) }; let r = f(1); print!("called{} t15 ", r.1); }
fn t16() { let v = Some(D(1)); let f = || -> i32 { return 1; match v { Some(ref x) => x.0, None => 2 } }; print!("{} ", f()); let g = || -> Option<D> { return None; { { v } } }; g(); print!("called t16 "); }
