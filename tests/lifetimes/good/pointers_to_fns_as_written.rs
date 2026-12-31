// A variable has the type that is written for it, also where the value's binds other lifetimes.
#![allow(warnings)]
mod fnself {
    pub type F = fn(p: &mut P);
    pub struct P<'a, 'b: 'a> { i: usize, f: &'a [F], d: &'a mut S<'b> } pub struct S<'b>(&'b mut u32);
    impl P<'_, '_> {
        fn next(&mut self) {
            let next: fn(&mut Self) = self.f[self.i];
            self.i += 1; next(self);
        }
    }
    pub struct Q<'a, 'b> { i: usize, f: &'a [fn(&mut Q)], d: &'a mut S<'b> }
    impl<'a, 'b> Q<'a, 'b> {
        fn next(&mut self) {
            let next: fn(&mut Self) = self.f[self.i];
            next(self);
        }
        fn next2(&mut self) { let next: fn(&mut Q<'a, 'b>) = self.f[self.i]; next(self); }
    }
    impl Q<'_, '_> {
        fn next3(&mut self) {
            let next: fn(&mut Self) = self.f[self.i];
            next(self);
        }
    }
}
mod fn1 {
    pub struct Q<'a, 'b> { f: &'a [fn(&mut Q)], d: &'a mut &'b mut u32 }
    pub fn next<'a, 'b>(q: &mut Q<'a, 'b>) { let next: fn(&mut Q<'a, 'b>) = q.f[0]; }
}
mod fn2 {
    pub struct R<'a> { d: &'a mut u32 }
    pub fn next<'a, 'b>(q: fn(&mut R)) { let next: fn(&mut R<'a>) = q; }
    pub struct Q<'a> { f: fn(&mut Q), d: &'a u32 }
    pub fn next2<'a, 'b>(q: Q<'a>) { let next: fn(&mut Q<'a>) = q.f; }
    pub struct S<'a> { f: fn(&mut R), d: &'a u32 }
    pub fn next3<'a, 'b>(q: S<'a>) { let next: fn(&mut R<'a>) = q.f; }
    pub fn next4<'a, 'b>(q: fn(&mut R)) { let next: fn(&mut R<'a>); next = q; }
    pub fn next5<'a, 'b>(q: &[fn(&mut R)]) { let next: fn(&mut R<'a>) = q[0]; }
}
fn main() {}
