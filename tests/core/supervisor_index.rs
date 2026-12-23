extern "C" { fn putchar(c: i32) -> i32; } fn n(x: u32) { if x > 9 { n(x / 10) } unsafe { putchar(48 + (x % 10) as i32); } } fn o(x: u32) { n(x); unsafe { putchar(32); } }
#[derive(Clone, Copy)] struct A { s: [u32; 3], r: &'static [u32; 3] } struct B<'a> { s: &'a [u32; 3] }
static K: [u32; 3] = [70, 71, 72]; static L: [u32; 3] = [80, 81, 82];
fn main() {
    let (a, b) = (A { s: [1, 2, 3], r: &K }, A { s: [4, 5, 6], r: &L });
    let q = &b; let mut p = &a; o(p.s[{ p = q; 1 }]); p = &a; o(p.r[{ p = q; 2 }]); p = &a; o((*p.r)[{ p = q; 0 }]);
    let mut x = a; o(x.s[{ x = b; 1 }]); let mut i = 0; o(x.s[{ i += 1; i }] + x.s[{ i += 1; i }]);
    let c = [7, 8, 9]; let d = [10, 11, 12]; let mut z = B { s: &c }; o(z.s[{ z = B { s: &d }; 1 }]); let mut m = [1u32, 2, 3]; o(m[{ m[1] = 50; 1 }]); more();
}
#[derive(Clone, Copy)] struct T3 { a: u32, b: u32, c: u32 }
#[allow(dead_code)] fn more() {
    let mut a = [T3 { a: 1, b: 2, c: 3 }, T3 { a: 4, b: 5, c: 6 }]; let b = [T3 { a: 7, b: 8, c: 9 }, T3 { a: 10, b: 11, c: 12 }];
    a[{ a = b; 1 }] = a[0]; o(a[1].a + a[1].b * 10 + a[1].c * 100); let mut t = T3 { a: 1, b: 1, c: 1 }; let mut u = [T3 { a: 0, b: 0, c: 0 }; 2]; u[{ t.a = 9; 0 }] = t; o(u[0].a);
    let s1: &[u32] = &[1, 2, 3]; let s2: &[u32] = &[4, 5, 6, 7]; let mut s = s1; o(s1[{ s = s2; 2 }] + s[3]); let mut w = [1u128, 2]; let mut k = 5u128; w[{ k = 6; 1 }] = k; o(w[1] as u32);
    let mut q = &[1u32, 2, 3]; let r = &[9u32, 8, 7]; let e = q[{ q = r; 0 }] + q[{ let z = q[2] as usize - 6; z }]; o(e);
}
