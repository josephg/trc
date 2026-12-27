use std::collections::HashMap;
struct W<A, B>(A, Option<B>);
fn mk<T>() -> Option<T> { None }
fn two<A, B>(a: A) -> W<A, B> { W(a, None) }
fn dflt<T: Default>() -> T { T::default() }
fn m1() { let m = HashMap::new(); }
fn m3() { let w = mk(); }
fn m4() { let w = two(1); }
fn m5() { let w = dflt(); }
fn m6() { let w = vec![Vec::new()]; }
fn m7() { let (a, b) = (Vec::new(), 1); }
fn m8() { let r = Ok(1); }
fn m9() { let r = Err("a"); }
fn n1() { let x = &[]; }
fn n2() { let x = []; }
fn n3() { mk(); }
fn n4() { dflt(); }
fn n5() { Vec::new(); }
fn n6() { None; }
fn n7() { let x = std::mem::size_of(); }
fn n8() { let s = "a".into(); }
fn n9() { let x = |a| a; }
fn o1() { let x = |a: u8, b| 1; }
fn o2() { let mut v = Vec::new(); v.len(); }
fn o3() { let v = Some(None); }
fn o5() { let x; }
fn o7() { let v: Vec<_> = Vec::new(); }
fn o8() { let v: Vec<_>; }
fn p1() { let it = [1].iter().map(|x| x.foo()).collect::<Vec<_>>(); }
fn p2() { let x = Default::default(); }
fn p3() { let b = Box::new(None); }
fn p5() { let x = Vec::new().len(); }
fn p7() { for x in Vec::new() {} }
fn p8() { let c = std::cell::RefCell::new(None); }
fn p9() { let x = None.unwrap(); }
fn main() {}
fn q1() { let o = |x| x.len(); }
fn q2() { let v = vec![1].iter().map(|x| dflt()).count(); }
