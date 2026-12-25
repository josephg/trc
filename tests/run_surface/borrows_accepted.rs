// What the check of borrows must accept.
#![allow(warnings)]
struct N { next: Option<Box<N>>, v: i32 }
fn g1() { let mut v = vec![1]; v.push(v.len()); let a = &v[0]; println!("{a}"); v.push(2); }
fn g2(mut n: &mut N) -> &mut N { while n.next.is_some() { n = n.next.as_mut().unwrap(); } n }
fn g4(s: &str) -> &str { let t = s.trim(); let u = &t[1..]; u }
fn g5() { let mut a = [1, 2]; let (x, y) = a.split_at_mut(1); x[0] = y[0]; a[0] = 1; }
fn g6() { let mut v = vec![1]; let mut c = || v.push(1); c(); c(); v.push(2); }
fn g7(v: &mut Vec<i32>) { let n = &mut *v; n.push(1); v.push(2); let k = &mut v[0]; *k = 1; }
fn g8(l: &mut N) -> i32 { let mut c = Some(&mut *l); let mut s = 0; while let Some(x) = c { s += x.v; c = x.next.as_deref_mut(); } s }
fn main() {}
fn h1() { let x = [1, 2].iter(); for i in x { print!("{i}"); } let y = &String::new(); println!("{y}"); let e: &mut [i32] = &mut []; e.len(); }
fn h2() -> usize { let s = String::from("ab"); let t = s.trim().to_string().as_str().len(); t }
fn h3() -> *const i32 { let x = 1; &x }
fn h4(x: &mut [i32]) { if let [a, r @ ..] = x { r[0] = *a; *a = 2; } if let [r @ .., b] = x { r[0] = 1; *b = r[0]; } }
fn h5() -> String { let v = vec![String::new()]; let s = &{ v }; s[0].clone() }
trait L { fn l(&self) {} }
fn inner<F: FnOnce() -> &'static dyn L>(f: F) { f().l() }
fn i1(logger: &'static dyn L) { inner(|| logger) }
fn i2(a: &mut Vec<i32>) { let mut s = &mut *a; two(&mut s, 1); two(s, s.len()); fn two(a: &mut Vec<i32>, i: usize) { a.push(i as i32); } }
fn i3(mut s: &mut &mut Vec<i32>) { two(s, s.len()); fn two(a: &mut Vec<i32>, i: usize) { a.push(i as i32); } }
struct J1(&'static [i32], i32);
impl J1 { fn g(&self) -> &i32 { &self.1 } fn r(&self) -> &i32 { &self.g() } fn e(&self) -> &[i32] { match self.1 { 0 => &[][..], 1 => &[1, 2][..1], _ => self.0 } } }
fn j2(a: &mut &'static [i32]) { *a = &[][..]; }
const J3: [i32; 2] = [1, 2];
fn j4(i: usize) -> &'static i32 { &J3[i] }
fn j5() -> &'static i32 { &(42,).0 }
struct K0<'a>(&'a i32); impl Drop for K0<'_> { fn drop(&mut self) {} }
fn k1() { let mut x = 1; let d = K0(&x); drop(d); x = 2; let _ = x; }
fn k2() { let mut x = 1; let v = vec![&x]; x = 2; let _ = x; }
fn k3(c: bool) { let mut x = 1; let d; if c { d = K0(&x); drop(d); } x = 2; let _ = x; }
fn k4() { let x = 1; let d = K0(&x); let e = (K0(&x), 1); drop(e.0); }
fn k5() { let mut m = std::collections::HashMap::new(); let s = String::from("a"); m.insert(s.as_str(), 1); let b: Box<&str> = Box::new(&s); let mut p = [1, 2].iter().peekable(); p.peek(); }
fn k6() -> usize { let x = std::cell::RefCell::new(vec![1]); let n = x.borrow().len(); n }
fn k7() { let v; let x = 1; v = vec![&x]; }
fn k8(m: &std::sync::Mutex<Vec<i32>>) -> usize { m.lock().unwrap().push(1); let g = m.lock().unwrap(); g.len() }
fn k9() { let mut l: Vec<i32> = vec![1]; { let d = l.drain(..); } l.push(1); for x in l.drain(..) {} l.clear(); }
fn l1() { fn h() -> i32 { 1 } let x = &h(); let y = (&h(), [&h()]); let z = Some(&h()); let w = { let a = 1; &h() }; let v = if *x == 1 { &h() } else { &h() }; let _ = *x + *y.0 + *y.1[0] + *z.unwrap() + *w + *v; }
struct L2<'a> { a: &'a i32 }
fn l3() { fn h() -> i32 { 1 } let l = L2 { a: &h() }; let _ = *l.a; loop { let b = &h(); if *b == 1 { break; } } }
fn l4(a: &mut [i32]) { let mut v = vec![1, 2]; let n = v[v.len() - 1]; a[a.len() - 1] = n; let i = 0; v[i + 1] = 3; let mut w = vec![0]; w[v[0] as usize] = 1; }
struct M1 { m: std::cell::RefCell<Vec<i32>>, n: i32 }
fn m1(s: &mut M1) { if s.m.borrow().is_empty() { s.n = 1; s.m = Default::default(); } while s.m.borrow().len() < 3 && !s.m.borrow().is_empty() { s.m = Default::default(); } match s.n { 1 => s.m.borrow_mut().push(1), n if s.m.borrow().len() == 1 => s.m = Default::default(), _ => { s.m = Default::default(); } } if s.m.borrow().len() == 1 || s.m.borrow().len() == 2 { s.m = Default::default(); } else { s.m = Default::default(); } }
fn m2(s: &mut M1) -> usize { let n = if s.n == 1 { s.m.borrow().len() } else { s.m.borrow().len() + 1 }; s.m = Default::default(); let x = s.m.borrow().len(); s.m = Default::default(); while let Some(x) = s.m.borrow_mut().pop() { if x == 1 { break; } } s.m = Default::default(); if let Some(x) = s.m.borrow().first() { drop(*x); } s.m = Default::default(); n + x }
fn n1(m: &std::sync::Mutex<Vec<i32>>) -> Option<i32> { if let Ok(g) = m.lock() { return g.first().copied(); } match m.lock() { Ok(g) => Some(g.len() as i32), Err(_) => None } }
fn n2() -> i32 { let m = std::sync::Mutex::new(1); if let Ok(g) = m.lock() { drop(g); } let n = match m.lock() { Ok(g) => *g, Err(_) => 0 }; let b: Box<[usize]> = vec![1, 0].into(); let mut c = b.clone(); c[c[0]] = 2; for x in c[..1].iter_mut() { *x = 1; } n }
fn n3<'a>(o: &'a Option<std::sync::Arc<std::collections::HashMap<String, i32>>>, k: &str) -> Option<&'a i32> { o.as_ref()?.get(k) }
fn n4<'a>(r: Result<&'a Vec<i32>, ()>) -> Result<std::slice::Iter<'a, i32>, ()> { Ok(r?.iter()) }
fn o1() { struct B([u8]); impl B { fn new(b: &[u8]) -> &B { unsafe { std::mem::transmute(b) } } fn as_bytes(&self) -> &[u8] { &self.0 } } impl std::ops::Index<std::ops::RangeInclusive<usize>> for B { type Output = Self; fn index(&self, r: std::ops::RangeInclusive<usize>) -> &Self { Self::new(&self.as_bytes()[*r.start()..=*r.end()]) } } }
fn o2() { struct Pd; impl Pd { fn it(&self) -> It<'_> { todo!() } } struct It<'a>(Box<dyn Tr<'a>>); trait Tr<'a> {} fn f(m: Option<Pd>) { match () { () if let Some(n) = m && let it = n.it() => {} _ => {} } } fn g(m: Option<Pd>) { if let Some(n) = m { if let it = n.it() {} } } }
fn o3() { use std::rc::Rc; struct Foo<'r>(&'r mut i32); impl<'r> Drop for Foo<'r> { fn drop(&mut self) { *self.0 += 1; } } let mut n = 0; { let _: Rc<dyn Send> = Rc::new(Foo(&mut n)); } assert_eq!(1, n); }
fn o4() { struct S<'a>(&'a mut u8); impl<'a> Drop for S<'a> { fn drop(&mut self) { *self.0 += 1; } } fn a<T>(_: T) {} let mut c = 0; let _ = S(&mut c); a(S(&mut c)); assert_eq!(c, 2); }
fn o5() { use std::cell::Cell; use std::cmp::Ordering; struct Evil<'a, 'b>(Cell<(&'a [i32], &'b [i32])>); impl PartialEq for Evil<'_, '_> { fn eq(&self, _other: &Self) -> bool { true } } impl Eq for Evil<'_, '_> {} impl PartialOrd for Evil<'_, '_> { fn partial_cmp(&self, _other: &Self) -> Option<Ordering> { None } } let x = &[1, 2]; let _u = { let a = Box::new([7, 8]); let y = [Evil(Cell::new((x, &*a)))]; let _ = &y[..] <= &y[..]; let [Evil(c)] = y; c.get().0 }; }
fn o6() { struct D(Vec<i32>); impl Drop for D { fn drop(&mut self) {} } fn f() -> D { D(vec![]) } let D(ref x) = f(); let ref y = f(); let (a, _) = (f(), f()); let _ = (x, &y.0, &a.0); }
fn o7() { let mut v = vec![1]; let n = Some(&v).map(|p| p.len()); v.push(n.unwrap()); let w = Some(&v).map(|p| p).is_some(); v.push(w as usize); }
fn o8() { let (mut a, b) = (1, 2); let mut p = &b; let q = &a; let mut f = || p = q; f(); drop(p); a = 3; let mut q = &b; { let mut g = |x| q = x; g(&b); } drop(q); a += 1; drop(a); }
fn o9() { let mut v = vec![3, 1]; v.sort_by(|a, b| b.cmp(a)); let m = v.iter().map(|x| x).max().copied(); v.push(m.unwrap()); let s: Vec<i32> = v.iter().filter(|x| **x > 1).map(|x| *x).collect(); v.extend(s); }
