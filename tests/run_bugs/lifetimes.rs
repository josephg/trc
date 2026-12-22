// Lifetimes that may be left out, and names that are declared: one module per case.
mod m0 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f(x: &u8) -> &u8 { x }  }
mod m1 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f(x: &u8, y: u8) -> &u8 { x }  }
mod m2 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f(x: R) -> &u8 { loop {} }  }
mod m3 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f(x: R) -> R { x }  }
mod m4 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f(x: &'static u8) -> &u8 { x }  }
mod m5 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f<'a>(x: (&'a u8, &'a u8)) -> &u8 { x.0 }  }
mod m6 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f() -> R<'static> { loop {} }  }
mod m7 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f(x: Al) -> &u8 { x }  }
mod m8 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f(x: &T0<u8>) -> T0<&u8> { loop {} }  }
mod m9 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f(x: fn(&u8) -> &u8) {}  }
mod m10 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f(x: fn(a: &u8, _: u8) -> &u8) {}  }
mod m11 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f(x: for<'a> fn(&'a u8, &u8) -> &'a u8) {}  }
mod m12 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f(x: impl Fn(&u8) -> &u8) {}  }
mod m13 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f<T: for<'a> Tr<'a>>(x: T) {}  }
mod m14 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f<T>(x: T) where T: for<'a> Tr<'a> {}  }
mod m15 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f<T>(x: T) where for<'a> T: Tr<'a> {}  }
mod m16 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f<T>(x: T) where for<'a> &'a T: Tr<'a> {}  }
mod m17 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f<T: Fn(&u8) -> &u8>(x: T) {}  }
mod m18 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f<T: Fn(R) -> R>(x: T) {}  }
mod m19 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f<'a, T: Iterator<Item = &'a u8>>(x: T) {}  }
mod m20 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f<'a>() -> &'a u8 { loop {} }  }
mod m21 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f<'a, 'b: 'a>(x: &'a u8, y: &'b u8) -> &'a u8 { y }  }
mod m22 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f<'a, T>(x: &'a T) where T: 'a, 'a: 'static {}  }
mod m23 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; struct A<'a> { x: R<'a>, y: &'a R<'static> }  }
mod m24 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; struct A { x: fn(&u8) -> &u8 }  }
mod m25 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; struct A<'a, T: 'a>(&'a T);  }
mod m26 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; struct A<'a, T>(&'a T) where T: 'a;  }
mod m27 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; struct A { #[cfg(any())] x: &u8, y: u8 }  }
mod m28 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; enum E { R(u8), B }  }
mod m29 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; enum E<'a> { R(R<'a>), Q { x: Q<'a, 'static> } }  }
mod m30 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; type A<'a> = &'a u8;  }
mod m31 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; type A = fn(&u8) -> &u8;  }
mod m32 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; const A: &u8 = &1;  }
mod m33 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; const A: Option<R> = None;  }
mod m34 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; const A: Option<R<'_>> = None;  }
mod m35 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; const A: fn(&u8) -> &u8 = |x| x;  }
mod m36 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; static A: &[&str] = &["a"];  }
mod m37 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; impl R<'_> { fn g() {} }  }
mod m38 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; impl<'a> R<'a> { fn g() {} }  }
mod m39 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; impl<'a> R<'a> { fn g(&self) -> &'a u8 { self.0 } }  }
mod m40 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; impl<'a> R<'a> { fn g(&self, x: &u8) -> &u8 { self.0 } }  }
mod m41 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; impl<'a> R<'a> { fn g(self, x: &'a u8) -> &u8 { self.0 } }  }
mod m42 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; impl<'a> R<'a> { fn g(&mut self) -> &u8 { self.0 } }  }
mod m43 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; impl<'a> R<'a> { fn g(&'a self, x: &u8) -> &u8 { self.0 } }  }
mod m44 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; impl<'a> R<'a> { fn g(self: &Self, x: &u8) -> &u8 { self.0 } }  }
mod m45 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; impl<'a> R<'a> { fn g(self: &'a Self, x: &u8) -> &u8 { self.0 } }  }
mod m46 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; impl<'a> R<'a> { fn g(self: &R<'a>, x: &u8) -> &u8 { self.0 } }  }
mod m47 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; impl<'a> R<'a> { fn g(self: Self, x: &u8) -> &u8 { x } }  }
mod m48 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; impl<'a> R<'a> { fn g<'b>(&'b self, x: &u8) -> &u8 { self.0 } }  }
mod m49 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; impl<'a> R<'a> { const X: &u8 = &1; }  }
mod m50 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; impl<'a> R<'a> { const X: &'a u8 = &1; }  }
mod m51 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; impl R<'_> { const X: &'static u8 = &1; }  }
mod m52 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; impl T0<u8> { const X: &u8 = &1; }  }
mod m53 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; impl T0<&u8> { fn g() {} }  }
mod m54 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; impl Ge for &u8 { type N = u8; }  }
mod m55 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; impl<'a> Ge for &'a u8 { type N = &'a u8; }  }
mod m56 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; impl Ge for R<'_> { type N = u8; }  }
mod m57 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; impl Tr<'_> for u8 {}  }
mod m58 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; impl<'a> Tr<'a> for u8 {}  }
mod m59 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; impl<'a, T: Tr<'a>> Tr<'a> for T0<T> {}  }
mod m60 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; impl<T> Ge for T0<T> where for<'b> T: Tr<'b> { type N = u8; }  }
mod m61 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; impl<T> Ge for T0<T> where T: Fn(&T) -> &T { type N = u8; }  }
mod m62 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; trait X { fn f(&self) -> &u8; }  }
mod m63 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; trait X { fn f(&self, x: &u8) -> &u8; }  }
mod m64 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; trait X { fn f(self: &Self, x: &u8) -> &u8; }  }
mod m65 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; trait X<'a> { fn f(x: &'a u8); }  }
mod m66 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; trait X<'a>: Tr<'a> {}  }
mod m67 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; trait X: for<'a> Tr<'a> {}  }
mod m68 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; trait X { type Y<'a>: Tr<'a> where Self: 'a; }  }
mod m69 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; trait X<'a> { type Y: Tr<'a>; const Z: &'a u8; }  }
mod m70 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; trait X { const Z: &u8; }  }
mod m71 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f<'a>(y: &'a u8) { let x: &'a u8 = y; let z: R<'a> = R(x); let w: R = R(x); let v: &'_ u8 = x; }  }
mod m72 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f<'a>(y: &'a u8) { fn g<'a>(x: &'a u8) -> &'a u8 { let y: &'a u8 = x; y } }  }
mod m73 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f<'a>(y: &'a u8) { struct S<'a>(&'a u8); struct U<'b>(&'b u8); }  }
mod m74 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f() { let x: for<'a> fn(&'a u8) -> &'a u8 = |x| x; }  }
mod m75 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f() { 'b: loop { break 'b; } }  }
mod m76 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f<'b>() { 'b: loop { let x: &'b u8 = &1; break 'b; } }  }
mod m77 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; impl<'a> R<'a> { fn g(&self) { let x: &'a u8 = self.0; let y: R<'a> = R(x); } }  }
mod m78 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f(x: &u8) -> (&u8, &u8) { (x, x) }  }
mod m79 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f(x: &u8) -> [&u8; 2] { [x, x] }  }
mod m80 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f(x: [&u8; 2]) -> &u8 { x[0] }  }
mod m81 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f(x: *const &u8) -> &u8 { loop {} }  }
mod m82 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f((x, y): (&u8, u8)) -> &u8 { x }  }
mod m83 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f(R(x): R) -> &u8 { x }  }
mod m84 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f(&x: &u8) -> &u8 { &1 }  }
mod m85 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f<const N: usize>(x: &[u8; N]) -> &[u8] { x }  }
mod m86 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f<T>(x: &T) -> &T where T: Copy { x }  }
mod m87 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f(x: Option<Al>) -> Option<Al> { x }  }
mod m88 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f(x: &u8) -> impl Copy + '_ { x }  }
mod m89 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f(x: u8) -> impl Fn(&u8) -> &u8 { |x| x }  }
mod m90 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f<'a>(x: &'a u8) -> impl Copy + use<'a> { x }  }
mod m91 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; mod m { pub struct M<'a>(pub &'a u8); pub struct P; } fn f() -> m::P { loop {} }  }
mod m92 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; mod m { pub struct R; pub fn f() -> R { R } } use m::R as Q2; fn f() -> Q2 { Q2 }  }
mod m93 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; extern "C" { fn ex(x: &u8) -> &u8; }  }
mod m94 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f<'a>(x: R<'a>) -> R { x }  }
mod m95 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f(x: &str) -> &'_ str { x }  }
mod m96 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f<F>(x: F) where F: Fn(&u8) -> &u8, F: Copy {}  }
mod m97 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f<F>(x: F) where F: for<'a> Fn(&'a u8, &u8) -> &'a u8 + 'static {}  }
mod m98 { struct R<'a>(&'a u8); struct Q<'a, 'b>(&'a u8, &'b u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } type Al<'a> = &'a u8; fn f<'r, F: Into<Option<R<'r>>>>(x: F) {}  }
mod m99 { struct R<'a>(&'a u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } trait G1<T> {} fn f(x: &impl G1<u8>) -> &u8 { loop {} }  }
mod m100 { struct R<'a>(&'a u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } trait G1<T> {} fn f<'a>(x: impl G1<&'a u8>) {}  }
mod m101 { struct R<'a>(&'a u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } trait G1<T> {} fn f<'a>(x: impl G1<&'a u8> + 'a) {}  }
mod m102 { struct R<'a>(&'a u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } trait G1<T> {} fn f(x: impl for<'a> Tr<'a>) {}  }
mod m103 { struct R<'a>(&'a u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } trait G1<T> {} fn f(x: impl Fn(&u8, &u8)) {}  }
mod m104 { struct R<'a>(&'a u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } trait G1<T> {} fn f(x: impl FnOnce(R) -> R) {}  }
mod m105 { struct R<'a>(&'a u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } trait G1<T> {} fn f(x: &u8, y: impl FnOnce(R) -> R) -> &u8 { x }  }
mod m106 { struct R<'a>(&'a u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } trait G1<T> {} fn f(x: impl G1<fn(&u8) -> &u8>) {}  }
mod m107 { struct R<'a>(&'a u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } trait G1<T> {} fn f(x: &u8) -> impl Iterator<Item = &u8> { [x].into_iter() }  }
mod m108 { struct R<'a>(&'a u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } trait G1<T> {} fn f() { let x: fn(&u8) -> R = |x| R(x); }  }
mod m109 { struct R<'a>(&'a u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } trait G1<T> {} fn f<'a>() { let x: fn(&u8, &'a u8) -> &'a u8 = |x, y| y; }  }
mod m110 { struct R<'a>(&'a u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } trait G1<T> {} fn f() { let x: for<'a> fn(&u8, &'a u8) -> &'a u8 = |x, y| y; }  }
mod m111 { struct R<'a>(&'a u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } trait G1<T> {} fn f<'a>(x: &'a &'a u8) -> &u8 { x }  }
mod m112 { struct R<'a>(&'a u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } trait G1<T> {} mod m { pub struct R; pub mod n { pub fn g() -> super::R { super::R } } }  }
mod m113 { struct R<'a>(&'a u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } trait G1<T> {} mod m { use super::R as Q; pub struct S<'a>(Q<'a>); }  }
mod m114 { struct R<'a>(&'a u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } trait G1<T> {} struct Foo<'a, T = &'a u8>(T, &'a u8);  }
mod m115 { struct R<'a>(&'a u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } trait G1<T> {} fn f<'a, 'b>(x: &'a u8, y: &'b u8) where 'a: 'b, 'b: 'a {}  }
mod m116 { struct R<'a>(&'a u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } trait G1<T> {} trait X { type Y<'a> where Self: 'a; fn f(&self) -> Self::Y<'_>; }  }
mod m117 { struct R<'a>(&'a u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } trait G1<T> {} struct Foo<'a>(&'a u8); impl<'a> Foo<'a> { fn new(x: &'a u8) -> Self { Foo(x) } fn n2(x: &'a u8) -> Foo { Foo(x) } }  }
mod m118 { struct R<'a>(&'a u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } trait G1<T> {} struct Ref<'a>(&'a u8); fn f<Ref>(x: Ref) -> Ref { x }  }
mod m119 { struct R<'a>(&'a u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } trait G1<T> {} const X: for<'a> fn(&'a u8) -> &'a u8 = |x| x;  }
mod m120 { struct R<'a>(&'a u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } trait G1<T> {} fn f() where for<'a> &'a u8: Copy {}  }
mod m121 { struct R<'a>(&'a u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } trait G1<T> {} fn f() where for<'a> fn(&'a u8, &u8) -> &'a u8: Copy {}  }
mod m122 { struct R<'a>(&'a u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } trait G1<T> {} fn f() where &'static u8: Copy {}  }
mod m123 { struct R<'a>(&'a u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } trait G1<T> {} fn f() where fn(&u8) -> &u8: Copy {}  }
mod m124 { struct R<'a>(&'a u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } trait G1<T> {} impl<'a> G1<&'a u8> for T0<&u8> {}  }
mod m125 { struct R<'a>(&'a u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } trait G1<T> {} impl G1<&u8> for T0<&u8> {}  }
mod m126 { struct R<'a>(&'a u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } trait G1<T> {} impl G1<fn(&u8) -> &u8> for T0<&u8> {}  }
mod m127 { struct R<'a>(&'a u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } trait G1<T> {} impl<T> G1<T> for T0<u8> where T: Fn(&u8), { }  }
mod m128 { struct R<'a>(&'a u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } trait G1<T> {} impl<'a, const N: usize> G1<&'a [u8; N]> for T0<[u8; N]> {}  }
mod m129 { struct R<'a>(&'a u8); struct T0<T>(T); trait Tr<'a> {} trait Ge { type N; } trait G1<T> {} impl Ge for u8 { type N = R<'static>; } fn f(x: <u8 as Ge>::N) -> <u8 as Ge>::N { x }  }
fn main() {}
