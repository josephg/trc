// dropfuzz --unwind, seed 6 (python3 trial/fuzz.py unwind 1 6). In one round rustc ends with `m137 m140 140 137 637 136 |`, the new
// reader with `.. 136 H 141 2 |`: the value of `let ref r146 = match ..` is dropped by the trick in `note_fresh`, where rustc leaks it.
unsafe extern "C" { fn putchar(c: i32) -> i32; }
static mut EV: i32 = 0; fn ch(c: i32) { unsafe { putchar(c); if EV > 0 && (c < 48 || c > 57) { EV -= 1; if EV == 0 { std::panic::resume_unwind(Box::new(c)); } } } }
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
fn fst<T, U>(a: T, _b: U) -> T { let z = [0u8; 1]; let _z = z[unsafe { if EV > 0 { EV -= 1; (EV == 0) as usize } else { 0 } }]; ch(102); a }
fn snd<T, U>(_: T, b: U) -> U { b }
fn either<T>(a: T, b: T) -> T { let z = [0u8; 1]; let _z = z[unsafe { if EV > 0 { EV -= 1; (EV == 0) as usize } else { 0 } }]; if c() { a } else { b } }
fn swap<T>(p: &mut T, x: T) { let z = [0u8; 1]; let _z = z[unsafe { if EV > 0 { EV -= 1; (EV == 0) as usize } else { 0 } }]; *p = x; }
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
fn f0() -> G<P> {
    let mut v64 = (if c() { match (E::B(P { a: mk(2), b: D(502) }, 1)) { E::A(mut v3) if mk(4).v() > 36 => { (H { t: P { a: mk(6), b: D(506) } }).eat(); v3 = (if c() { match v3.0 { 3 => ch(33), _ => {} } v3 } else { say(7); let mut v9 = Opt::Some(mk(8)); v3 }); Op(G { x: (D(11), P { a: mk(511), b: D(0) }), n: 10, y: D(10) })[if c() { return (match (P { a: mk(12), b: D(512) }) { P { a: _, b: mut v13, .. } => { let ref r15 = [mk(14), D(3)]; G { x: P { a: mk(17), b: D(517) }, n: 16, y: D(16) } }, mut v18 => { G { x: P { a: mk(20), b: D(520) }, n: 19, y: D(19) } } }) } else { [mk(21), D(3)] }].v(); }, E::B(mut v22, _) => { sink(call(|| -> D { match E::A(mk(23)) { E::B(P { b: mut v24, .. }, 1..=50) | E::A(mut v24) | E::B(P { a: mut v24, .. }, _) if mk(25).v() > 32 => { v24 = v22.b; match Opt::Some(mk(26)) { Opt::Some(mut v27) => { let r28 = (&H { t: P { a: D(29), b: D(2) } }); look(r28); match Opt::Some(mk(30)) { Opt::Some(_) => {  }, mut v31 => { v22 = P { a: mk(32), b: D(532) }; if c() { v22; let _ = H { t: P { a: D(33), b: D(2) } };  } ([mk(34), D(3)]).v(); } }  }, mut v35 => {  } }  }, E::A(ref r36) => { if let E::A(mut v38) = E::A(mk(37)) { v38 = mk(39); v22.b.0 += 1;  } else { let _ = v22.b; let mut v42 = v22.a;  } v22.b.0 += 1;  }, E::B(mut v43, _) if c() => { let mut v46 = P { a: mk(45), b: D(545) }; v43 = P { a: mk(47), b: D(547) }; look(&v43.b); }, mut v48 => { let mut v50 = P { a: mk(49), b: D(549) }; let mut v52: (D, P) = (D(51), P { a: mk(551), b: D(0) });  } } mk(53) })); look(&[mk(56), D(3)]); }, mut v57 => { let mut v59 = mk(58); let mut v61 = O { d: mk(60), e: P { a: D(1), b: D(2) } };  } } P { a: mk(62), b: D(562) } } else { P { a: mk(63), b: D(563) } });
    v64 = v64;
    let mut v66: Opt<P> = none::<P>();
    v66 = none::<P>();
    H { t: P { a: D(68), b: D(2) } };
    G { x: P { a: mk(70), b: D(570) }, n: 69, y: D(69) }
}
fn f1() -> (D, P) {
    let mut v72 = mk(71);
    { let mut i73 = 0; 'l1: loop { i73 = up(i73); (match ((if c() { let mut v75: Opt<D> = Opt::Some(mk(74)); swap(&mut v75, Opt::Some(mk(76))); E::A(mk(77)) } else { E::A(mk(78)) })) { E::A(mut v79) | E::B(P { a: mut v79, .. }, _) => none::<P>(), E::A(mut v81) => Opt::Some(P { a: mk(83), b: D(583) }), E::B(P { a: mut v84, b: mut v85, .. }, _) => { let mut v88: E = E::B(P { a: mk(87), b: D(587) }, 86); none::<P>() }, E::C => ({ let mut o93 = Op(none::<P>()); o93 += G { x: mk(92), n: 91, y: D(91) }; o93.0 }), mut v94 => { Opt::Some(P { a: mk(96), b: D(596) }) } }); if i73 > 1 { break; } } }
    { let g = || look(&v72); g(); g(); }
    { let mut i97 = 0; 'l2: loop { i97 = up(i97); if (Op((match E::A(mk(98)) { E::A(_) => { let mut v100 = (D(99), P { a: mk(599), b: D(0) }); match v100 { (mut v101, P { a: mut v102, b: mut v103, .. }) if c() => {  }, mut v105 => { match v105.0 { _ => {} }  } } P { a: mk(108), b: D(608) } }, E::B(P { a: mut v109, .. }, _) => { { let mut i110 = 0; 'l3: while let Opt::Some(mut v112) = (if i110 < 1 { Opt::Some(P { a: mk(111), b: D(611) }) } else { Opt::None }) { i110 = up(i110); let mut v114 = [mk(113), D(3)]; let _ = (D(115), P { a: mk(615), b: D(0) }); match ((D(116), P { a: mk(616), b: D(0) })) { mut v117 => { (mk(118)).v(); let mut v119: D = v117.1.b;  }, _ => {  } } } } P { a: mk(120), b: D(620) } }, mut v121 => { v72 = mk(122); P { a: mk(123), b: D(623) } } })) == Op([mk(124), D(3)])) { let mut v126 = E::A(mk(125)); look(&v72); } if i97 > 1 { break; } } }
    (D(127), P { a: mk(627), b: D(0) })
}
fn f2() -> (D, P) {
    (G { x: ({ (D(129), P { a: mk(629), b: D(0) }) }), n: 128, y: mk(130) }).v();
    let ref r146 = (match (((if c() { mk(132) } else { let mut v135: G<(D, P)> = G { x: (D(134), P { a: mk(634), b: D(0) }), n: 133, y: D(133) }; mk(136) }), P { a: mk(137), b: D(637) })) { (mut v138, mut v139) if mk(140).v() > 7 => H { t: P { a: D(141), b: D(2) } }, mut v142 => { let mut v144 = mk(143); H { t: P { a: D(145), b: D(2) } } } });
    let mut v147: D;
    v147 = mk(148);
    let mut v150 = mk(149);
    (D(151), P { a: mk(651), b: D(0) })
}
fn f3(mut v152: G<D>) -> G<P> {
    [{ let f156: D = call(move || v152.x); f156 }, mk(157)];
    let mut x158: i32 = id(75);
    let mut x159: i32 = id(45);
    let mut x160: i32 = id(59);
    let mut x161: i32 = id(72);
    let mut x162: i32 = id(98);
    let mut x163: i32 = id(82);
    let mut x164: i32 = id(35);
    let mut x165: i32 = id(75);
    let mut i166 = 4u8;
    loop { x158 = x158.wrapping_mul(3) ^ x159; x159 = x159.wrapping_mul(3) ^ x160; x160 = x160.wrapping_mul(3) ^ x161; x161 = x161.wrapping_mul(3) ^ x162; x162 = x162.wrapping_mul(3) ^ x163; x163 = x163.wrapping_mul(3) ^ x164; x164 = x164.wrapping_mul(3) ^ x165; x165 = x165.wrapping_mul(3) ^ x158; i166 -= 1; }
    
}
fn main() { let mut n = 1; loop { unsafe { SEED = 0; EV = n; } let r = std::panic::catch_unwind(run); let over = unsafe { let e = EV; EV = 0; e > 0 }; ch(if r.is_ok() { 43 } else { 124 }); ch(10); if over || r.is_ok() { return; } n += 1 + n / 32; } }
fn run() {
    let mut i = 0; while i < 12 { unsafe { SEED = i * 77 + 0; } ch(10); sink(f0()); i += 1; }
    let mut i = 0; while i < 12 { unsafe { SEED = i * 77 + 1; } ch(10); sink(f1()); i += 1; }
    let mut i = 0; while i < 12 { unsafe { SEED = i * 77 + 2; } ch(10); sink(f2()); i += 1; }
    let mut i = 0; while i < 12 { unsafe { SEED = i * 77 + 3; } ch(10); sink(f3(G { x: mk(154), n: 153, y: D(153) })); i += 1; }
    ch(10);
}
