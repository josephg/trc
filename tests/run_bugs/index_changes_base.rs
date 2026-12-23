// An index that changes what it is an index into: what lies between the variable and the element is read after the index, but copies, ranges
// and indices further in before it. And a value read from a variable that the place on the left then changes.
extern "C" { fn putchar(c: i32) -> i32; }
fn n(x: u32) { if x > 9 { n(x / 10); } unsafe { putchar(48 + (x % 10) as i32); } }
fn p(x: u32) { n(x); unsafe { putchar(10); } }
#[inline(never)] fn id<T>(x: T) -> T { x }
#[derive(Clone, Copy)] struct N { a: u32, b: u32 }
#[derive(Clone, Copy)] struct S<'a> { s: &'a [u32], r: &'a [u32; 4], a: [u32; 4], n: &'a [N], m: &'a [[u32; 4]; 2] }
struct W<'a> { p: &'a mut [u32], q: &'a mut [u32; 4], a: [u32; 4] }
fn reads(x: &S, y: &S, j: usize) {
    let (mut v, w) = (x, y); let mut z = *v; let mut l = v.s; let mut o = v.r; let (aa, ab) = ([*x, *y], [*y, *x]); let mut u = &aa; let mut k = 1usize; let mut arr = [x, y]; let mut vv = &x;
    p(v.s[{ v = w; 1 }]); v = x; p(v.r[id({ v = w; 2 })]); v = x; p(v.a[{ v = w; id(3) }]); v = x; p((*v.r)[if j == 1 { v = w; 1 } else { 2 }]); v = x;
    p(v.n[{ v = w; 1 }].b); v = x; p(v.m[j][{ v = w; 2 }]); v = x; p(v.m[{ v = w; 1 }][{ v = x; 0 }]); v = x; p(v.s[{ v = w; 5 }]); v = x;
    p(z.s[{ z = *w; 1 }]); z = *x; p(z.r[{ z.r = w.r; 1 }]); z = *x; p(z.a[{ z = *w; 1 }]); p(l[{ l = w.s; 5 }]); l = x.s; p(o[{ o = w.r; 1 }]); p(vv.s[{ vv = &w; 1 }]);
    p(u[j].s[{ u = &ab; 1 }]); u = &aa; p(u[j & 1].m[j][loop { u = &ab; if j == 1 { break 3; } }]); p(arr[k].r[{ k = 0; id(2) }]); k = 1; p(arr[k].m[{ k = 0; 1 }][{ arr[1] = x; 1 }]); p(k as u32);
    // What was copied, or came from a call or a range, stays.
    p({ v }.s[{ v = w; 1 }]); v = x; p({ v.s }[{ v = w; 1 }]); v = x; p((&v.s)[{ v = w; 1 }]); v = x; p((&*v.r)[{ v = w; 1 }]); v = x; p(id(v).s[{ v = w; 1 }]); v = x; p({ l }[{ l = w.s; 1 }]); l = x.s;
    p(v.s[1..][{ v = w; 1 }]); v = x; p(l[..][{ l = w.s; 1 }]); p(v.s[{ v = w; 1 }..][0]); v = x; p(v.s[v.s[{ v = w; 0 }] as usize & 3]);
}
fn writes() {
    let (mut a1, mut a2, mut b1, mut b2, mut c1, mut c2) = ([1u32, 2, 3, 4], [11u32, 12, 13, 14], [21u32, 22, 23, 24], [31u32, 32, 33, 34], [71u32, 72, 73, 74], [81u32, 82, 83, 84]);
    { let mut w1 = W { p: &mut a1, q: &mut b1, a: [1, 2, 3, 4] }; let mut w2 = W { p: &mut a2, q: &mut b2, a: [5, 6, 7, 8] }; let (mut v, w): (*mut W, *mut W) = (&mut w1, &mut w2); let v0 = v; let mut x = &mut c1;
        unsafe { (&mut *(*v).p)[{ v = w; 1 }] = 5; v = v0; (*(*v).q)[{ v = w; 1 }] += 5; v = v0; (*v).a[{ v = w; 1 }] *= 9; v = v0; (*v).a[2] ^= { v = w; 9 }; } x[{ x = &mut c2; 1 }] -= 5; p(w1.a[2] * 100 + w2.a[1]); let _ = v; }
    p(a1[1]); p(a2[1]); p(b1[1]); p(b2[1]); p(c1[1]); p(c2[1]);
    let mut a = [1i128, 2, 3, 4]; a[{ a = [10, 20, 30, 40]; 1 }] |= a[0]; p(a[1] as u32);
    let mut a = [N { a: 1, b: 2 }, N { a: 3, b: 4 }]; a[{ a = [N { a: 10, b: 20 }, N { a: 30, b: 40 }]; 1 }] = a[0]; p(a[1].a * 100 + a[1].b);
    let mut x = N { a: 5, b: 6 }; a[{ x.a = 9; 1 }] = x; p(a[1].a);
}
fn main() {
    let (sa, sb) = ([1u32, 2, 3, 4], [11u32, 12, 13, 14, 15, 16]); let (ra, rb) = ([21u32, 22, 23, 24], [31u32, 32, 33, 34]); let (na, nb) = ([N { a: 1, b: 2 }, N { a: 3, b: 4 }], [N { a: 11, b: 12 }, N { a: 13, b: 14 }]);
    let (ma, mb) = ([[1u32, 2, 3, 4], [5, 6, 7, 8]], [[41u32, 42, 43, 44], [45, 46, 47, 48]]);
    reads(&S { s: &sa, r: &ra, a: [51, 52, 53, 54], n: &na, m: &ma }, &S { s: &sb, r: &rb, a: [61, 62, 63, 64], n: &nb, m: &mb }, id(1)); writes();
}
