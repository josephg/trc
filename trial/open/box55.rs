// python3 trial/fuzz.py box 1 55, without -O: the program of the new reader ends with signal 11 and prints nothing; rustc's and today's
// reader's do not. No panic is needed. due/box_out*.rs are attempts to make it small; they are all right. Cause not found.
unsafe extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i32) { if n >= 10 { num(n / 10); } ch(48 + n % 10); }
fn say(n: i32) { ch(46); num(n); ch(32); }
static mut SEED: u32 = 0;
fn c() -> bool { unsafe { SEED = SEED.wrapping_mul(1103515245).wrapping_add(12345); SEED >> 16 & 1 == 1 } }
struct D(i32);
impl Drop for D { fn drop(&mut self) { num(self.0); ch(32); } }
struct P { a: D, b: D }
struct G<T> { x: T, n: i32, y: D }
struct O { d: D, e: P }
impl Drop for O { fn drop(&mut self) { ch(79); num(self.d.0); ch(32); self.e.a = mk(900); } }
struct H<T> { t: T }
impl<T> Drop for H<T> { fn drop(&mut self) { ch(72); ch(32); } }
enum E { A(D), B(P, i32), C }
enum Opt<T> { None, Some(T) }
trait Val { fn v(&self) -> i32; fn me(self) -> Self where Self: Sized; fn eat(self) where Self: Sized { ch(101); } }
impl Val for D { fn v(&self) -> i32 { self.0 } fn me(self) -> D { self } }
impl Val for P { fn v(&self) -> i32 { self.a.0 + self.b.0 } fn me(self) -> P { P { b: self.b, a: self.a } } }
impl Val for (D, P) { fn v(&self) -> i32 { self.0.v() + self.1.v() } fn me(self) -> (D, P) { let (a, b) = self; (a, b) } }
impl<T: Val> Val for G<T> { fn v(&self) -> i32 { self.x.v() + self.n } fn me(self) -> G<T> { if self.n > 50 { return G { n: 1, ..self }; } self } }
impl Val for O { fn v(&self) -> i32 { self.d.0 } fn me(self) -> O { self } fn eat(self) { let _x = &self.e; ch(111); } }
impl<T: Val> Val for H<T> { fn v(&self) -> i32 { self.t.v() } fn me(self) -> H<T> { self } }
impl Val for E { fn v(&self) -> i32 { match self { E::A(d) => d.0, E::B(p, n) => p.v() + *n, E::C => 0 } } fn me(self) -> E { match self { E::A(d) => E::A(d), x => x } } }
impl<T: Val> Val for Opt<T> { fn v(&self) -> i32 { match self { Opt::Some(x) => x.v(), _ => 7 } } fn me(self) -> Opt<T> { if let Opt::Some(x) = self { Opt::Some(x) } else { Opt::None } } }
impl Val for [D; 2] { fn v(&self) -> i32 { self[0].0 - self[1].0 } fn me(self) -> [D; 2] { self } }
fn mk(n: i32) -> D { ch(109); num(n); ch(32); D(n) }
fn none<T>() -> Opt<T> { Opt::None }
fn id<T>(x: T) -> T { x }
fn sink<T>(_: T) { ch(115); }
fn fst<T, U>(a: T, _b: U) -> T { ch(102); a }
fn snd<T, U>(_: T, b: U) -> U { b }
fn either<T>(a: T, b: T) -> T { if c() { a } else { b } }
fn swap<T>(p: &mut T, x: T) { *p = x; }
fn call<T, F: FnOnce() -> T>(f: F) -> T { ch(99); f() }
fn call_mut<F: FnMut()>(mut f: F) { f(); f(); }
struct Op<T>(T);
impl<T, U> std::ops::Add<U> for Op<T> { type Output = T; fn add(self, _: U) -> T { ch(43); self.0 } }
impl<T, U> std::ops::Shl<U> for Op<T> { type Output = U; fn shl(self, u: U) -> U { ch(60); u } }
impl<T, U> std::ops::AddAssign<U> for Op<T> { fn add_assign(&mut self, _: U) { ch(61); } }
impl<T, U> std::ops::Index<U> for Op<T> { type Output = T; fn index(&self, _: U) -> &T { ch(35); &self.0 } }
impl<T, U> PartialEq<Op<U>> for Op<T> { fn eq(&self, _: &Op<U>) -> bool { ch(63); c() } }
// Loops that would never end panic, whatever is said of overflow.
fn up(n: i32) -> i32 { if n > 40 { panic!(); } n + 1 }
fn less(n: i32) -> i32 { if n == 0 { panic!(); } n - 1 }
fn look<T: Val>(x: &T) -> i32 { say(x.v()); x.v() }
struct Al; static mut LIVE: [u64; 2] = [0; 2]; #[global_allocator] static AL: Al = Al;
fn mix(p: *mut u8, l: std::alloc::Layout) -> u64 { (p as usize as u64).wrapping_mul(l.size() as u64 * 64 + l.align() as u64 + 1) }
unsafe impl std::alloc::GlobalAlloc for Al {
    unsafe fn alloc(&self, l: std::alloc::Layout) -> *mut u8 { unsafe { let p = std::alloc::GlobalAlloc::alloc(&std::alloc::System, l); LIVE[0] = LIVE[0].wrapping_add(1); LIVE[1] = LIVE[1].wrapping_add(mix(p, l)); p } }
    unsafe fn dealloc(&self, p: *mut u8, l: std::alloc::Layout) { unsafe { LIVE[0] = LIVE[0].wrapping_sub(1); LIVE[1] = LIVE[1].wrapping_sub(mix(p, l)); std::alloc::GlobalAlloc::dealloc(&std::alloc::System, p, l) } }
}
fn live(at: [u64; 2]) { unsafe { let mut n = LIVE[0].wrapping_sub(at[0]); putchar(if n != 0 { 35 } else if LIVE[1] == at[1] { 61 } else { 33 }); while n != 0 { putchar(48 + (n % 10) as i32); n /= 10; } } }
impl<T: Val> Val for Box<T> { fn v(&self) -> i32 { (**self).v() } fn me(self) -> Box<T> { if self.v() > 60 { return Box::new((*self).me()); } self } }
trait Any_ { fn w(&self) -> i32; fn eaten(self: Box<Self>) -> i32; }
impl<T: Val> Any_ for T { fn w(&self) -> i32 { self.v() } fn eaten(self: Box<Self>) -> i32 { let x = *self; x.v() } }
impl Val for Vec<D> { fn v(&self) -> i32 { let mut n = self.len() as i32; for x in self { n += x.0; } n } fn me(mut self) -> Vec<D> { if self.len() > 1 { let x = self.remove(0); self.push(x); } if c() { self.pop(); } if c() { self.insert(0, mk(800)); } if c() { return self.into_iter().rev().collect(); } self } fn eat(self) { for x in self { if x.0 % 2 == 0 { break; } } } }
fn dy<'a, T: Val + 'a>(b: Box<T>) -> i32 { let d: Box<dyn Any_ + 'a> = b; if c() { d.eaten() } else { d.w() } }
struct Q<'a> { n: D, o: Box<dyn Any_ + 'a>, s: Box<[D]> }
fn dc<'a, T: Val + 'a>(b: Box<T>) -> i32 {
    let mut d: Box<dyn Any_ + 'a> = b; let f = || d.w(); let mut n = f(); if c() { let g = || { let h = || d.w() + f(); h() }; n += g(); }
    if c() { let mut k = || d = Box::new(mk(701)); k(); if c() { k(); } } if c() { let m = move || d.w(); n + m() } else if c() { call(|| d.eaten()) } else { n } }
fn dd<'a, T: Val + 'a>(b: Box<T>) -> i32 {
    let d: Box<dyn Any_ + 'a> = Box::new(b); let e = Box::new(d); let f = || e.w(); let n = f(); if c() { return call(move || e.eaten()); } if c() { let d = *e; return n + (|| d.w())(); } n }
fn dq<'a, T: Val + 'a>(b: Box<T>) -> i32 {
    let mut q = Q { n: mk(702), o: if c() { b } else { Box::new(b) }, s: if c() { Box::new([mk(703), mk(704)]) } else { Box::new([]) } };
    let f = || q.o.w() + q.s.len() as i32 + q.n.0; let n = f(); { let r = &q; let g = || r.o.w() + (|| r.s.len() as i32)(); say(g()); }
    if c() { let mut g = || { for x in q.s.iter_mut() { *x = mk(705); } q.o = Box::new(mk(706)); }; g(); }
    if c() { let g = move || q.o.w() + n; g() } else if c() { let g = || { let o = q.o; o.eaten() }; g() } else { n } }
fn dt<'a, T: Val + 'a>(b: Box<T>) -> i32 { let d: Box<dyn Two + 'a> = Box::new((mk(707), b)); let f = || d.two(); f() + d.two() }
trait Two { fn two(&self) -> i32; }
impl<T: Val> Two for (D, T) { fn two(&self) -> i32 { self.0.0 + self.1.v() } }
fn u0(x: Box<dyn Any_>) -> i32 { if c() { x.eaten() } else { x.w() } }
fn u1(x: Box<[D]>) -> i32 { let n = x.len() as i32; if c() { let mut v = x.into_vec(); let y = v.pop().unwrap(); return y.0 + v.len() as i32; } n + x[1].0 }
struct Fd<T> { n: D, o: T }
impl<T> Fd<T> { fn new(n: i32, o: T) -> Fd<T> { Fd { n: mk(n), o } } }
fn f0() -> i32 {
    let mut v11: (D, P) = ((if c() { Box::new(P { a: mk(3), b: D(503) }); say(4); D(5) } else { call(|| -> D { mk(6) }) }), (*Box::new(P { a: mk(10), b: D(510) }).me()));
    let mut v13: H<P> = H { t: P { a: D(12), b: D(2) } };
    let mut v15: E = E::A(mk(14));
    swap(&mut v13, H { t: P { a: D(16), b: D(2) } });
    swap(&mut v13, H { t: P { a: D(17), b: D(2) } });
    v11 = (D(18), P { a: mk(518), b: D(0) });
    let mut v19: Opt<P>;
    20
}
fn f1(mut v21: G<(D, P)>) -> () {
    v21 = v21;
    match Opt::Some(v21.x.1) { Opt::Some(mut v25) if mk(26).v() > 20 => { if (dc(({ let mut i27 = 0; 'l1: loop { i27 = up(i27); let mut v29 = mk(28); let mut v31 = Opt::Some(mk(30)); sink(Box::new(P { a: mk(33), b: D(533) })); if i27 > 1 { break Box::new(G { x: mk(36), n: 35, y: D(35) }); } } })) > 39) {  } else { v25 = v25;  } match v25.b { D(5) => ch(33), _ => {} }  }, mut v39 => {  } }
    let _ = none::<D>();
    
}
fn f2() -> () {
    { let mut i41 = 0; while mk(42).v() < 600 && i41 < 1 { i41 = up(i41); match (({ let mut i43 = 0; loop { i43 = up(i43); Box::new((D(45), P { a: mk(545), b: D(0) })); let mut v47: Vec<D> = vec![mk(46)]; if c() {  } if i43 > 1 { break (*Box::new((D(49), P { a: mk(549), b: D(0) }))); } } })) { mut v50 if mk(51).v() > 5 => { v50.1.a; let mut v53 = mk(52); look(&v53); }, _ => {  } } } }
    E::B((if c() { P { a: mk(56), b: mk(57) }; say(58); (if c() { P { a: mk(59), b: D(559) } } else { let mut v61 = mk(60); let mut v63 = Opt::Some(mk(62)); P { a: mk(64), b: D(564) } }) } else { P { a: mk(65), b: D(565) } }), 54);
    let mut v67 = vec![mk(66)];
    v67 = v67;
    
}
fn f3(mut v68: [D; 2]) -> i32 {
    let _ = v68;
    if (mk(70)).v() > 3 || look(&v68) > 9 { let mut v74 = P { a: ({ v68 = v68; mk(72) }), b: mk(73) };  } else {  }
    let mut v80 = snd((mk(76), P { a: mk(77), b: D(577) }).me(), E::A(({ mk(79) })));
    if let Opt::Some(_) = (snd(Opt::Some(P { a: mk(82), b: D(582) }), if c() { return 83 } else { ({ Opt::Some(mk(84)) }) })) { Box::new((*Box::new(G { x: mk(88), n: 87, y: D(87) })));  } else if let Opt::Some(P { a: ref r90, b: mut v91, .. }) = none::<P>() { let r92 = &({ let mut v93: E = v80; vec![mk(95), mk(96), v91] }); look(r92); v68 = (match id(Opt::Some(mk(97))) { Opt::Some(mut v98) if mk(99).v() > 21 => { let mut v100: (D, P); let mut v102: H<P> = H { t: P { a: D(101), b: D(2) } }.me(); v68 }, mut v103 => { v68 } }); look(&O { d: mk(104), e: P { a: D(1), b: D(2) } }); }
    105
}
fn main() {
    let mut i = 0; while i < 12 { unsafe { SEED = i * 77 + 0; } ch(10); let at = unsafe { LIVE }; sink(f0()); live(at); i += 1; }
    let mut i = 0; while i < 12 { unsafe { SEED = i * 77 + 1; } ch(10); let at = unsafe { LIVE }; sink(f1(G { x: (D(23), P { a: mk(523), b: D(0) }), n: 22, y: D(22) })); live(at); i += 1; }
    let mut i = 0; while i < 12 { unsafe { SEED = i * 77 + 2; } ch(10); let at = unsafe { LIVE }; sink(f2()); live(at); i += 1; }
    let mut i = 0; while i < 12 { unsafe { SEED = i * 77 + 3; } ch(10); let at = unsafe { LIVE }; sink(f3([mk(69), D(3)])); live(at); i += 1; }
    ch(10);
}
