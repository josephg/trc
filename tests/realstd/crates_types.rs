// Small things that crates.io crates do and that were missing: impls, bounds, associated types, inference.
// unpin
mod m0 {
    fn u<T: Unpin>(_: T) {} use std::pin::Pin; trait W { fn p(self: Pin<&mut Self>); } impl W for Vec<u8> { fn p(self: Pin<&mut Self>) { self.get_mut().push(1); } } struct D(Vec<u8>, String, Box<i32>, std::rc::Rc<u8>, std::collections::HashMap<u8, u8>);
    pub fn main() { u(vec![1u8]); u(D(vec![], String::new(), Box::new(1), std::rc::Rc::new(1), Default::default())); let mut v = vec![0u8]; Pin::new(&mut v).p(); println!("{}", v.len()); }
}
// Self::Output literal
mod m1 {
    struct S { a: usize, b: usize } impl std::ops::Add<usize> for S { type Output = Self; fn add(self, o: usize) -> Self::Output { Self::Output { a: self.a + o, b: self.b } } }
    trait T { type Out; fn f() -> Self::Out; } struct Q<X> { x: X } impl T for u8 { type Out = Q<u8>; fn f() -> Self::Out { Self::Out { x: 4 } } }
    pub fn main() { let s = S { a: 1, b: 2 } + 3; println!("{} {} {}", s.a, s.b, u8::f().x); let S { a, .. } = s; println!("{a}"); }
}
// as _ in closures
mod m2 {
    use std::error::Error; struct E { source: Option<Box<dyn Error + Send + Sync>> }
    impl E { fn source(&self) -> Option<&(dyn Error + 'static)> { self.source.as_ref().map(|e| e.as_ref() as _) } }
    struct C { r: Option<Box<dyn std::io::Write + Send>> } impl C { fn s<W: 'static + std::io::Write + Send>(&mut self, w: Option<W>) { self.r = w.map(|w| Box::new(w) as _); } }
    pub fn main() { println!("{}", E { source: Some("a".into()) }.source().unwrap()); let mut c = C { r: None }; c.s(Some(std::io::stdout())); println!("{}", c.r.is_some()); }
}
// &[] as *const _
mod m3 {
    use std::ffi::c_void; fn f(p: *const c_void, n: usize) -> bool { let _ = p; n == 0 } pub fn main() { println!("{}", f(&[] as *const _, 0)); println!("{}", f(std::ptr::null() as *const _, 0)); println!("{}", f(&5 as *const _ as *const _, 0)); }
}
// inherent fns of one name for different args
mod m4 {
    struct C<T>(std::marker::PhantomData<T>); trait I<'a> {} impl<'a> I<'a> for u8 {} impl<'py, T: I<'py>> C<T> { fn wrap(&self, t: T) -> T { t } } impl<'py, T: I<'py>, E> C<Result<T, E>> { fn wrap(&self, t: Result<T, E>) -> Result<T, E> { t } }
    pub fn main() { println!("{}", C::<u8>(std::marker::PhantomData).wrap(3)); println!("{:?}", C::<Result<u8, i32>>(std::marker::PhantomData).wrap(Ok(3)).is_ok()); }
}
// null of inferred
mod m5 {
    struct A<T>(*const T); fn w(p: *const u8) -> bool { p.is_null() } fn mk(a: *const *const u8, _n: usize) -> bool { a.is_null() } pub fn main() { use std::ptr::null; println!("{}", mk(null() as *const _, 0)); println!("{}", w(null() as *const _)); }
}
// iter in assoc: size_hint
mod m6 {
    fn f<A, B>(p: A, r: B) -> Vec<u8> where A: IntoIterator<Item = u8>, B: IntoIterator<Item = u8>, A::IntoIter: ExactSizeIterator, { let mut p = p.into_iter(); let mut r = r.into_iter(); let n = p.len(); let _ = g(&mut p, &mut r); let mut v = p.collect::<Vec<_>>(); v.extend(r); v.push(n as u8); v } fn g(_a: &mut impl Iterator<Item = u8>, _b: &mut impl Iterator<Item = u8>) -> Option<u8> { None } pub fn main() { println!("{:?}", f([1, 2], [3])); }
}
// addr_of in closures of tuples
mod m7 {
    use std::ptr; struct E<T> { key: u8, value: T } struct I<'a, T> { e: *mut E<T>, n: bool, p: std::marker::PhantomData<&'a mut T> } impl<'a, T> I<'a, T> { fn nu(&mut self) -> Option<(*const u8, *mut T)> { if self.n { return None; } self.n = true; let entry = self.e; Some(unsafe { (ptr::addr_of!((*entry).key), ptr::addr_of_mut!((*entry).value)) }) } } impl<'a, T> Iterator for I<'a, T> { type Item = (&'a u8, &'a mut T); fn next(&mut self) -> Option<Self::Item> { self.nu().map(|(key, ptr)| (unsafe { &*key }, unsafe { &mut *ptr })) } }
    pub fn main() { let mut e = E { key: 1, value: 5 }; for (k, v) in (I { e: &mut e, n: false, p: std::marker::PhantomData }) { *v += *k as i32; } println!("{}", e.value); }
}
// generics assoc const in header of impl
mod m8 {
    trait S<const N: usize> { fn n() -> usize { N } } struct A; impl A { const L: usize = 8; } struct F<T>(T); trait K { const L: usize; } impl K for F<u8> { const L: usize = 3; } impl S<{ A::L }> for A {} impl S<{ F::<u8>::L }> for F<u8> {} const Q: usize = <F<u8> as K>::L; impl S<Q> for F<i8> {} pub fn main() { println!("{} {} {}", <A as S<8>>::n(), <F<u8> as S<3>>::n(), <F<i8> as S<3>>::n()); }
}
// as _ const arg
mod m9 {
    struct N<const O: u64>; impl<const O: u64> N<O> { fn new() -> u64 { O } } const T: i32 = 7; pub fn main() { println!("{}", N::<{ T as _ }>::new()); }
}
// cast to var after ptr
mod m10 {
    struct A<T> { l: u32, d: *mut T } impl<T> A<T> { unsafe fn len(&mut self) -> *mut u32 { &mut self.l } } struct R(u8); type F = unsafe fn(*mut u32, *mut *mut R) -> bool; unsafe fn f(a: *mut u32, b: *mut *mut R) -> bool { a.is_null() || b.is_null() }
    pub fn main() { let mut a: A<R> = A { l: 1, d: std::ptr::null_mut() }; let value = &mut a; let g: F = f; println!("{}", unsafe { (g)(value.len(), value as *mut _ as _) }); let _ = a.d; }
}
// trait fn of a prim by expected type
mod m11 {
    mod cast { pub trait From<S> { type Output; fn cast(s: S) -> Self::Output; } macro_rules! p { ($($s:ty => $($d:ty),+);+;) => { $($(impl From<$s> for $d { type Output = $d; fn cast(s: $s) -> $d { s as $d } })+)+ } } p! { u8 => f32, f64; f32 => f32, f64; f64 => f64; i32 => f64; } pub fn f64<T>(x: T) -> <f64 as From<T>>::Output where f64: From<T> { <f64 as From<T>>::cast(x) } }
    use cast::From as _0; trait Data { fn f64(self) -> f64; } macro_rules! d { ($($t:ty),+) => { $(impl Data for $t { fn f64(self) -> f64 { f64::cast(self) } } impl<'a> Data for &'a $t { fn f64(self) -> f64 { f64::cast(*self) } })+ } } d!(f32, f64, u8, i32); pub fn main() { println!("{} {}", 1.5f32.f64(), (&2.5f64).f64() + 3u8.f64()); }
}
// operators on refs in closures
mod m12 {
    use std::ops::*; #[derive(Clone, Debug, PartialEq)] struct B(u64); impl Div<B> for &B { type Output = B; fn div(self, o: B) -> B { B(self.0 / o.0) } } impl Div<u32> for B { type Output = B; fn div(self, o: u32) -> B { B(self.0 / o as u64) } } impl Div<B> for B { type Output = B; fn div(self, o: B) -> B { B(self.0 / o.0) } } impl<'a> Div<&'a B> for B { type Output = B; fn div(self, o: &B) -> B { B(self.0 / o.0) } } impl Mul<&B> for &B { type Output = B; fn mul(self, o: &B) -> B { B(self.0 * o.0) } } impl Shl<i32> for &B { type Output = B; fn shl(self, o: i32) -> B { B(self.0 << o) } } impl Shl<u64> for &B { type Output = B; fn shl(self, o: u64) -> B { B(self.0 << o) } } impl Add<B> for B { type Output = B; fn add(self, o: B) -> B { B(self.0 + o.0) } } impl Div<u64> for B { type Output = B; fn div(self, o: u64) -> B { B(self.0 / o) } }
    fn fix<F: Fn(&B) -> B>(mut x: B, m: u64, f: F) -> B { for _ in 0..m { x = f(&x); } x } impl B { fn cb(&self) -> B { fix(B(9), 9, move |s| { let q = self / (s * s); let t = (s << 1) + q; t / 3u32 }) } } pub fn main() { println!("{:?}", B(1000).cb()); }
}
// assoc types through macros and cells
mod m13 {
    use std::cell::Cell; trait S: 'static { type M: S<M = Self::M>; type A: S<M = Self::M>; const ZERO: Self; fn v(&self) -> Self::M; } macro_rules! s { ($($b:ty => $s:ident;)+) => { $( pub struct $s(Cell<$b>); impl S for $b { type M = Self; type A = $s; const ZERO: Self = 0; fn v(&self) -> Self::M { *self } } impl S for $s { type M = $b; type A = Self; const ZERO: Self = $s(Cell::new(0)); fn v(&self) -> $b { self.0.get() } } impl S for Cell<$b> { type M = $b; type A = Self; const ZERO: Self = Self::new(0); fn v(&self) -> Self::M { self.get() } } )+ } } s! { u8 => S8; u16 => S16; } fn f<T: S>() -> <T::A as S>::M { <T::A as S>::ZERO.v() } pub fn main() { println!("{} {}", f::<u8>(), f::<Cell<u16>>()); }
}
// const generic arg by as _
mod m14 {
    struct N<const O: u32>; impl<const O: u32> N<O> { unsafe fn new() -> Self { N } fn g(&self) -> u32 { O } } const T: u64 = 9; fn ex() -> u32 { unsafe { let c = N::<{ T as _ }>::new(); c.g() } } pub fn main() { println!("{}", ex()); }
}
mod m15 {
    fn f(k: *const u8, p: *mut i32) -> (&'static u8, &'static mut i32) { (unsafe { &*k }, unsafe { &mut *p }) } pub fn main() { let mut a = 3; *f(&1, &mut a).1 += 1; println!("{a}"); }
}
mod m16 {
    fn f<'a>(o: Option<(*const u8, *mut i32)>) -> Option<(&'a u8, &'a mut i32)> { o.map(|(k, p)| (unsafe { &*k }, unsafe { &mut *p })) } pub fn main() { println!("{}", f(None).is_none()); }
}
mod m17 {
    fn f<'a>(o: Option<(*const u8, *mut i32)>) -> Option<(&'a u8, i32)> { o.map(|(k, _)| (unsafe { &*k }, 1)) } pub fn main() { println!("{}", f(None).is_none()); }
}
mod m18 {
    fn f<'a>(o: Option<&'a u8>) -> Option<(&'a u8, i32)> { o.map(|k| ({ &*k }, 1)) } pub fn main() { println!("{}", f(None).is_none()); }
}
mod m19 {
    fn f<'a>(o: &'a u8) -> (&'a u8, i32) { let c = |k: &'a u8| ({ &*k }, 1); c(o) } pub fn main() { println!("{}", f(&1).0); }
}
mod m20 {
    pub fn main() { let c = |k: &'static u8| { ({ k }, 1) }; println!("{:?}", c(&1)); }
}
mod m21 {
    pub fn main() { let c = |k: &'static u8| (if *k == 1 { k } else { &2 }, 1); println!("{:?}", c(&1)); }
}
// ret as _ in map with expected unsized option
mod m22 {
    use std::io::Write; struct C { r: Option<Box<dyn Write + Send>> } impl C { fn f<W>(&mut self, r: Option<W>) -> &mut Self where W: 'static + Write + Send { self.r = r.map(|w| Box::new(w) as _); self } } pub fn main() { let mut c = C { r: None }; c.f(Some(std::io::sink())); println!("{}", c.r.is_some()); }
}
// null as _ into a call of a generic wrap
mod m23 {
    use std::marker::PhantomData; struct A<T>(*const u8, PhantomData<T>); impl<T> A<T> { unsafe fn w(p: *const u8) -> A<T> { A(p, PhantomData) } } unsafe fn c(a: *const u32, v: *const *const u8, n: i32, z: *const u16) -> *const u8 { if a.is_null() && v.is_null() && z.is_null() { n as usize as *const u8 } else { std::ptr::null() } } fn e<T>() -> A<T> { use std::ptr::null; unsafe { A::w(c(null() as *const _, null() as *const _, 5, null() as *const _)) } } pub fn main() { println!("{:?}", e::<u8>().0); }
}
// item of IntoIter
mod m24 {
    fn s<P: Iterator<Item = u8>>(p: &mut P) -> u8 { p.next().unwrap() } fn new<P, R>(p: P, r: R) -> Vec<u8> where P: IntoIterator, R: IntoIterator, <P as IntoIterator>::IntoIter: Iterator<Item = u8> + ExactSizeIterator, <R as IntoIterator>::IntoIter: Iterator<Item = u8> + ExactSizeIterator { let mut p = p.into_iter(); let mut r = r.into_iter(); let n = p.len() + r.len(); let a = s(&mut p); let mut v = p.collect::<Vec<_>>(); v.extend(&mut r); v.push(n as u8); v.push(a); v } pub fn main() { println!("{:?}", new([1, 2, 3], vec![4, 5])); }
}
// wrap twins with extra T
mod m25 {
    struct C<T>(T); trait I {} impl I for u8 {} impl<T: I> C<T> { fn wrap(&self, o: T) -> Result<T, ()> { Ok(o) } } impl<T: I, E> C<Result<T, E>> { fn wrap(&self, o: Result<T, E>) -> Result<T, E> { o } } pub fn main() { println!("{:?} {:?}", C(1u8).wrap(2), C(Ok::<u8, i8>(1)).wrap(Err(3))); }
}
// const in header 
mod m26 {
    struct AV<T>(T); struct Int; impl AV<Int> { const L16: usize = 4; } trait S<const N: usize> { fn n() -> usize { N } } mod m { use super::*; const LANE: usize = AV::<Int>::L16; impl S<LANE> for AV<Int> {} } #[derive(Clone, Copy)] struct U<const N: usize>([u8; N]); impl<const N: usize> U<N> { const LIMBS: usize = N; } type U4 = U<4>; trait Cat { type O; fn c(self) -> Self::O; } impl Cat for U4 { type O = U<{ U4::LIMBS * 2 }>; fn c(self) -> Self::O { U([self.0[0]; U4::LIMBS * 2]) } } impl From<[U4; 2]> for U<{ U4::LIMBS * 2 }> { fn from(a: [U4; 2]) -> Self { a[0].c() } } pub fn main() { println!("{} {} {}", <AV<Int> as S<4>>::n(), U([1; 4]).c().0.len(), U::from([U([1; 4]); 2]).0[1]); }
}
mod m27 {
    trait F<S> { type O; fn cast(s: S) -> Self::O; } impl F<f32> for f64 { type O = f64; fn cast(s: f32) -> f64 { s as f64 } } impl F<u8> for f64 { type O = f64; fn cast(s: u8) -> f64 { s as f64 } } fn g(a: f32) -> f64 { f64::cast(a) } pub fn main() { println!("{}", g(1.5)); }
}
mod m28 {
    trait F<S> { type O; fn cast(s: S) -> Self::O; } struct D; impl F<f32> for D { type O = f64; fn cast(s: f32) -> f64 { s as f64 } } impl F<u8> for D { type O = f64; fn cast(s: u8) -> f64 { s as f64 } } fn g(a: f32) -> f64 { D::cast(a) } pub fn main() { println!("{}", g(1.5)); }
}
mod m29 {
    trait F<S> { type O; fn cast(s: S) -> Self::O; } impl F<f32> for f64 { type O = f64; fn cast(s: f32) -> f64 { s as f64 } } impl F<f64> for f64 { type O = f64; fn cast(s: f64) -> f64 { s } } fn g(a: f32) -> f64 { f64::cast(a) } pub fn main() { println!("{}", g(1.5)); }
}
mod m30 {
    trait F<S> { type O; fn cast(s: S) -> Self::O; } impl F<f32> for f64 { type O = f64; fn cast(s: f32) -> f64 { s as f64 } } impl F<f32> for f32 { type O = f32; fn cast(s: f32) -> f32 { s } } fn g(a: f32) -> f64 { f64::cast(a) } pub fn main() { println!("{}", g(1.5)); }
}
mod m31 {
    trait F<S> { fn cast(s: S) -> S; } impl F<f32> for f64 { fn cast(s: f32) -> f32 { s } } impl F<u8> for f64 { fn cast(s: u8) -> u8 { s } } fn g(a: f32) -> f32 { f64::cast(a) } pub fn main() { println!("{}", g(1.5)); }
}
mod m32 {
    trait F<S> { fn cast(s: S) -> S; } impl F<f32> for f64 { fn cast(s: f32) -> f32 { s } } impl F<u8> for f64 { fn cast(s: u8) -> u8 { s } } fn g(a: f32) -> f32 { <f64>::cast(a) } pub fn main() { println!("{}", g(1.5)); }
}
mod m33 {
    trait F<S> { fn cast(s: S) -> u8; } impl F<f32> for f64 { fn cast(s: f32) -> u8 { 1 } } impl F<u8> for f64 { fn cast(s: u8) -> u8 { s } } fn g(a: f32) -> u8 { f64::kast(a) } trait G<S> { fn kast(s: S) -> u8; } impl<T> G<T> for f64 { fn kast(s: T) -> u8 { 1 } } pub fn main() { println!("{}", g(1.5)); }
}
// bitvec
mod m34 {
    use std::cell::Cell; const fn eq<A, B>() -> bool { std::mem::size_of::<A>() == std::mem::size_of::<B>() } trait S: 'static { type M: S<M = Self::M>; type Alias: S<M = Self::M>; const W: [(); 1]; } macro_rules! s { ($($b:ty => $s:ty;)+) => { $( impl S for $b { type M = Self; type Alias = $s; const W: [(); 1] = [(); eq::<Self, Self::Alias>() as usize]; } impl S for Cell<$b> { type M = $b; type Alias = Self; const W: [(); 1] = [()]; } )+ } } s! { u8 => Cell<u8>; u16 => Cell<u16>; } pub fn main() { println!("{:?} {:?}", <u8 as S>::W, <<u16 as S>::Alias as S>::W); }
}
mod m35 {
    trait S { type A; const W: [(); 1]; } impl S for u8 { type A = i8; const W: [(); 1] = [(); (std::mem::size_of::<Self::A>() == 1) as usize]; } pub fn main() { println!("{:?}", <u8 as S>::W); }
}
mod m36 {
    const fn eq<A, B>() -> bool { true } trait S { type A; const W: [(); 1]; } impl S for u8 { type A = i8; const W: [(); 1] = [(); eq::<Self, Self::A>() as usize]; } pub fn main() { println!("{:?}", <u8 as S>::W); }
}
mod m37 {
    const fn eq<A>() -> bool { true } trait S { type A; const W: usize; } macro_rules! s { ($($b:ty => $s:ty;)+) => { $( impl S for $b { type A = $s; const W: usize = [(); eq::<Self::A>() as usize].len(); } )+ } } s! { u8 => i8; } pub fn main() { println!("{:?}", <u8 as S>::W); }
}
// group
mod m38 {
    use std::ops::{Mul, Neg}; trait Field: Copy {} trait Group: Copy + Mul<Self::Scalar, Output = Self> + for<'a> Mul<&'a Self::Scalar, Output = Self> { type Scalar: Field; fn id() -> Self; } trait Curve: Group { type AffineRepr; fn aff(&self) -> Self::AffineRepr; }
    trait CGroup: Group { type Sub: Group<Scalar = Self::Scalar> + Into<Self>; } trait CCurve: Curve<AffineRepr = <Self as CCurve>::Affine> + CGroup { type Affine: CAffine<Curve = Self, Scalar = Self::Scalar> + Mul<Self::Scalar, Output = Self> + for<'r> Mul<&'r Self::Scalar, Output = Self>; }
    trait CAffine: Copy + Sized + 'static + Neg<Output = Self> + Mul<<Self as CAffine>::Scalar, Output = <Self as CAffine>::Curve> + for<'r> Mul<&'r <Self as CAffine>::Scalar, Output = <Self as CAffine>::Curve> { type Scalar: Field; type Curve: CCurve<Affine = Self, Scalar = Self::Scalar>; fn to(&self) -> Self::Curve; }
    #[derive(Clone, Copy)] struct F(u64); impl Field for F {} #[derive(Clone, Copy)] struct G(u64); #[derive(Clone, Copy)] struct A(u64); impl Neg for A { type Output = A; fn neg(self) -> A { A(!self.0) } }
    impl Mul<F> for G { type Output = G; fn mul(self, o: F) -> G { G(self.0 * o.0) } } impl Mul<&F> for G { type Output = G; fn mul(self, o: &F) -> G { G(self.0 * o.0) } } impl Mul<F> for A { type Output = G; fn mul(self, o: F) -> G { G(self.0 * o.0) } } impl Mul<&F> for A { type Output = G; fn mul(self, o: &F) -> G { G(self.0 * o.0) } }
    impl Group for G { type Scalar = F; fn id() -> G { G(1) } } impl Curve for G { type AffineRepr = A; fn aff(&self) -> A { A(self.0) } } impl CGroup for G { type Sub = G; } impl CCurve for G { type Affine = A; } impl CAffine for A { type Scalar = F; type Curve = G; fn to(&self) -> G { G(self.0) } }
    fn f<C: CAffine>(a: C, s: <C as CAffine>::Scalar) -> C::Curve { a.to() * s } pub fn main() { println!("{}", f(A(3), F(4)).0); }
}
mod m39 {
    trait CC { type Affine: CA<Curve = Self>; } trait CA: Sized { type Curve: CC<Affine = Self>; fn to(&self) -> Self::Curve; } struct A; struct G(u8); impl CC for G { type Affine = A; } impl CA for A { type Curve = G; fn to(&self) -> G { G(4) } } fn f<C: CA>(a: C) -> C::Curve { a.to() } pub fn main() { println!("{}", f(A).0); }
}
mod m40 {
    use std::ops::Mul; trait CC { type S; type Affine: CA<Curve = Self, S = Self::S>; } trait CA: Sized + Mul<<Self as CA>::S, Output = <Self as CA>::Curve> { type S; type Curve: CC<Affine = Self, S = Self::S>; fn to(&self) -> Self::Curve; } struct A; struct G(u8); impl CC for G { type S = u8; type Affine = A; } impl Mul<u8> for A { type Output = G; fn mul(self, o: u8) -> G { G(o) } } impl CA for A { type S = u8; type Curve = G; fn to(&self) -> G { G(4) } } fn f<C: CA>(a: C, s: C::S) -> C::Curve { a * s } pub fn main() { println!("{}", f(A, 4).0); }
}
// curve with AffineRepr
mod m41 {
    use std::ops::Mul; trait Cu { type R; type S; } trait CC: Cu<R = <Self as CC>::Affine> { type Affine: CA<Curve = Self, S = Self::S>; } trait CA: Sized + Mul<<Self as CA>::S, Output = <Self as CA>::Curve> { type S; type Curve: CC<Affine = Self, S = Self::S>; } pub fn main() { println!("1"); }
}
mod m42 {
    mod cfg_u { pub mod v { pub fn f() -> u8 { macro_rules! b { ($(($e:expr, $i:ident)),*) => { #[cfg(any($(target_os = $e),*))] fn imp() -> u8 { 1 } #[cfg(all($(not(target_os = $e)),*))] fn imp() -> u8 { 1 } } } b! { ("a", a), ("b", b) } imp() } } } pub fn main() { println!("{}", cfg_u::v::f()); }
}
// last with comma in rep of cfg
mod m43 {
    macro_rules! b { ($(($e:expr, $i:ident)),*) => { #[cfg(any($(target_os = $e),*))] fn imp() -> u8 { $(#[cfg(target_os = $e)] use std::$i::x;)* 1 } #[cfg(all($(not(target_os = $e)),*))] fn imp() -> u8 { 1 } } } pub fn main() { b! { ("a", a), ("b", b), ("c", c), ("d", d), ("e", e) } println!("{}", imp()); }
}
// pyo3
mod m44 {
    struct I { a: u8 } fn new(a: u8, #[cfg(not(feature = "m"))] b: &'static u8, #[cfg(feature = "m")] b: Box<dyn Iterator<Item = &'static u8>,>,) -> I { I { a: a + *b } } pub fn main() { println!("{}", new(1, &2).a); }
}
// windows-core
mod m45 {
    trait TypeKind { type TypeKind; } struct CopyT; impl TypeKind for u8 { type TypeKind = CopyT; } trait Type<T: TypeKind, C = <T as TypeKind>::TypeKind>: TypeKind + Sized { fn abi(&self) -> u8; } impl Type<u8> for u8 { fn abi(&self) -> u8 { *self } } trait Into2<T: TypeKind, C = <T as TypeKind>::TypeKind>: Sized where T: Type<T> { fn ip(self) -> u8; } impl<T> Into2<T> for Option<&T> where T: Type<T> { fn ip(self) -> u8 { match self { Some(x) => x.abi(), None => 0 } } } pub fn main() { println!("{}", Into2::<u8>::ip(Some(&3u8))); }
}
// doc of a macro call inside
mod m46 {
    macro_rules! sc { (#[doc = r" SAFETY:"] $($(#[$attr:meta])* $m:ident!$a:tt;)*) => { const _: () = { $($(#[$attr])* $m!$a;)* }; } } macro_rules! im { ($t:ty) => { impl T for $t {} } } trait T { fn f(&self) -> u8 { 3 } }
    sc! {
     /// SAFETY:
     /// - more
     ///   text
     #[cfg(all())] im!(u8);
     im!(u16);
    }
    pub fn main() { println!("{}", 1u8.f() + 1u16.f()); }
}
// default naming the parameter before, no bound at the impl
mod m47 {
    trait K { type K; } trait T<A: K, C = <A as K>::K> { fn f(&self) -> u8 { 1 } } struct S; impl<A> T<A> for S where A: K {} impl K for u8 { type K = u8; } pub fn main() { println!("{}", T::<u8>::f(&S)); }
}
// the bound comes from another trait
mod m48 {
    trait K { type K; } trait B<A: K>: K {} trait T<A: K, C = <A as K>::K> { fn f(&self) -> u8 { 1 } } struct S; impl<A> T<A> for S where A: B<A> {} impl K for u8 { type K = u8; } impl B<u8> for u8 {} pub fn main() { println!("{}", T::<u8>::f(&S)); }
}
// the same with a default
mod m49 {
    trait K { type K; } trait B<A: K, C = <A as K>::K>: K {} trait T<A: K, C = <A as K>::K> { fn f(&self) -> u8 { 1 } } struct S; impl<A> T<A> for S where A: B<A> {} impl K for u8 { type K = u8; } impl B<u8> for u8 {} pub fn main() { println!("{}", T::<u8>::f(&S)); }
}
// the simplest
mod m50 {
    trait K { type K; } trait B<A: K, C = <A as K>::K>: K { fn g(&self) -> u8 { 2 } } impl K for u8 { type K = u8; } impl B<u8> for u8 {} fn f<A: B<A>>(a: A) -> u8 { a.g() } pub fn main() { println!("{}", f(1u8)); }
}
// a fragment that is cut out
mod m51 {
    macro_rules! u { ($b:expr) => {{ #[cfg(not(nope))] { #[cfg(not(nope))] $b #[cfg(nope)] false } #[cfg(nope)] true }}; } pub fn main() { println!("{}", u!({ let a = 1; a == 1 })); }
}
mod m52 {
    trait T { const K: bool; } struct R<'a>(&'a u8); impl<'a> T for R<'a> { const K: bool = if !cfg!(doc) { panic!("a") } else { false }; } impl T for u8 { const K: bool = true; } pub fn main() { println!("{}", u8::K); }
}
mod m53 {
    struct R<'a>(&'a u8); impl<'a> R<'a> { const K: bool = panic!("a"); } pub fn main() { println!("{}", 1); }
}
// long chain
mod m54 {
    struct S(u8); fn u<I: Iterator<Item = u8>>(i: I) -> u32 { i.map(|x| x as u32).sum() } pub fn main() { let (a, b): (Vec<S>, Option<S>) = (vec![S(1)], Some(S(2))); println!("{}", u(core::iter::once(1).chain(a.iter().map(|i| i.0)).chain(b.iter().map(|i| i.0)).chain(a.iter().map(|i| i.0)).chain(b.iter().map(|i| i.0)).chain(a.iter().map(|i| i.0)).chain(b.iter().map(|i| i.0)).chain(a.iter().map(|i| i.0)).chain(core::iter::once(1)).chain(a.iter().map(|i| i.0)).chain(b.iter().map(|i| i.0)).chain(a.iter().map(|i| i.0)).chain(b.iter().map(|i| i.0)).chain(a.iter().map(|i| i.0)).chain(b.iter().map(|i| i.0)).chain(a.iter().map(|i| i.0)).chain(b.iter().map(|i| i.0)).chain(b.iter().map(|i| i.0)).chain(b.iter().map(|i| i.0)))); }
}
// packed
mod m55 {
    use std::{marker::PhantomData, hash::{Hash, Hasher}}; #[repr(transparent)] struct Ix<R>(u8, PhantomData<R>); impl<R> Hash for Ix<R> { fn hash<H: Hasher>(&self, h: &mut H) { self.0.hash(h); } } #[repr(C, packed)] struct P<T> { p: *const T, b: Ix<T> } impl<T> Hash for P<T> { fn hash<H: Hasher>(&self, h: &mut H) { self.b.hash(h); } } pub fn main() { let p = P::<u64> { p: std::ptr::null(), b: Ix(3, PhantomData) }; let mut h = std::hash::DefaultHasher::new(); p.hash(&mut h); println!("{}", h.finish()); }
}
// a private import hides a glob
mod m56 {
    mod m { use super::*; pub use c::*; mod c { use super::super::R; mod r { pub struct R; } pub use r::*; pub fn f() -> R { 1 } } pub fn g() -> R { f() } } pub type R = u8; pub fn main() { println!("{}", m::g()); }
}
// type of a constant argument behind a path
mod m57 {
    mod m { pub struct N<const O: u16>; impl<const O: u16> N<O> { pub fn g(&self) -> u16 { O } pub fn h<const K: i64>() -> i64 { K + O as i64 } } pub fn f<const K: u8>() -> u8 { K } pub type A<const X: u16> = N<X>; } pub fn main() { const T: u32 = 300; println!("{} {} {} {}", m::f::<{ T as _ }>(), m::N::<{ T as _ }>.g(), m::N::<{ T as _ }>::h::<{ -(T as i64) as _ }>(), m::A::<{ T as _ }>::h::<{ T as _ }>()); }
}
// webpki
mod m58 {
    fn f(r: Option<Result<u8, u8>>) -> Result<u8, u8> { match r { Some(r) => return r, #[cfg(nope)] None => {} #[cfg(not(nope))] None => Err(1), } #[cfg(nope)] { Err(2) } } pub fn main() { println!("{:?} {:?}", f(None), f(Some(Ok(1)))); }
}
// if, block, macro before what is cut out
mod m59 {
    macro_rules! m { ($e:expr) => { $e } } fn a(x: bool) -> u8 { if x { 1 } else { 2 } #[cfg(nope)] return 3; } fn b() -> u8 { { 4 } #[cfg(nope)] { 5 } #[cfg(nope)] let x = 1; } fn c() -> u8 { m! { 6 } #[cfg(nope)] { 5 } } fn d() -> u8 { unsafe { 7 } #[cfg(nope)] fn x() {} } pub fn main() { println!("{} {} {} {} {}", a(true), a(false), b(), c(), d()); }
}
// windows
mod m60 {
    trait TypeKind { type TypeKind; } trait Type<T: TypeKind, C = <T as TypeKind>::TypeKind>: TypeKind + Sized + Clone { fn abi(&self) -> u8 { 4 } } trait Rt: Type<Self> { const S: u8; } trait CanInto<T>: Sized where T: Clone { fn ci(&self) -> T; } #[derive(Clone)] struct U; struct Ref<T: Rt + 'static>(T); impl<T: Rt + 'static> CanInto<U> for Ref<T> { fn ci(&self) -> U { U } } impl TypeKind for u8 { type TypeKind = (); } impl Type<u8> for u8 {} impl Rt for u8 { const S: u8 = 3; } fn f<T: Rt>(t: T) -> u8 { T::S + t.abi() } pub fn main() { let _ = Ref(1u8).ci(); println!("{}", f(1u8)); }
}
// bitvec
mod m61 {
    struct B<T>([T]); impl<T> B<T> { fn t(s: &mut [T]) -> Result<&mut Self, u8> { if s.len() > 3 { return Err(1); } Ok(unsafe { &mut *(s as *mut [T] as *mut B<T>) }) } } impl<'a, T> TryFrom<&'a mut [T]> for &'a mut B<T> where T: Copy { type Error = &'a mut [T]; fn try_from(slice: &'a mut [T]) -> Result<Self, Self::Error> { let slice_ptr = slice as *mut [T]; B::t(slice).map_err(|_| unsafe { &mut *slice_ptr }) } } pub fn main() { let mut a = [1, 2, 3, 4]; println!("{}", <&mut B<i32>>::try_from(&mut a[..]).is_err()); println!("{}", <&mut B<i32>>::try_from(&mut a[1..]).is_ok()); }
}
// raw static as fragments
mod m62 {
    #![allow(static_mut_refs)] mod ffi { pub static mut X: i32 = 7; } macro_rules! a { ($t:expr) => { |_p: u8| &raw mut $t } } macro_rules! b { ($n:ty, $t:expr) => { fn f() -> *mut $n { $t(1) } } } b!(i32, a!(ffi::X)); pub fn main() { println!("{}", unsafe { *f() }); }
}
// drops of a tail before what is cut out
mod m63 {
    struct D(u8); impl Drop for D { fn drop(&mut self) { println!("d{}", self.0); } } fn f(x: Option<D>) -> D { let _a = D(1); match x { Some(d) => d, None => D(9) } #[cfg(nope)] { D(3) } } pub fn main() { let r = f(Some(D(2))); println!("{}", r.0); if r.0 == 2 { println!("x"); } #[cfg(nope)] { 3 } }
}
// alias of a module in a pattern
mod m64 {
    fn f(x: i32) -> u8 { match x { core::ffi::c_int::MIN..=-1 => 0, 0 => 1, 1..=core::ffi::c_int::MAX => 2 } } mod m { pub type A = u8; } fn g(x: u8) -> u8 { match x { m::A::MIN => 1, m::A::MAX => 2, _ => 3 } } pub fn main() { println!("{} {} {} {} {}", f(-3), f(0), f(9), g(0), g(255)); let core::ffi::c_int::MIN..=core::ffi::c_int::MAX = 3; }
}
fn main() { m0::main(); m1::main(); m2::main(); m3::main(); m4::main(); m5::main(); m6::main(); m7::main(); m8::main(); m9::main(); m10::main(); m11::main(); m12::main(); m13::main(); m14::main(); m15::main(); m16::main(); m17::main(); m18::main(); m19::main(); m20::main(); m21::main(); m22::main(); m23::main(); m24::main(); m25::main(); m26::main(); m27::main(); m28::main(); m29::main(); m30::main(); m31::main(); m32::main(); m33::main(); m34::main(); m35::main(); m36::main(); m37::main(); m38::main(); m39::main(); m40::main(); m41::main(); m42::main(); m43::main(); m44::main(); m45::main(); m46::main(); m47::main(); m48::main(); m49::main(); m50::main(); m51::main(); m52::main(); m53::main(); m54::main(); m55::main(); m56::main(); m57::main(); m58::main(); m59::main(); m60::main(); m61::main(); m62::main(); m63::main(); m64::main(); }
