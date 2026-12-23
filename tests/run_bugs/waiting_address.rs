// A reference is changed by a load through a register while an address made from its old value waits.
extern "C" { fn putchar(c: i32) -> i32; }
fn show(n: u64) { if n > 9 { show(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
fn line(n: u64) { show(n); unsafe { putchar(10); } }
#[derive(Clone, Copy)] struct S { a: u64, b: u64 }
#[inline(never)] fn two(x: &u64, y: usize) -> u64 { *x * 10 + y as u64 }
fn f1<'a>(mut o: &'a S, v: &[&'a S], i: usize) -> u64 { let r = two(&o.b, { o = v[i + 1]; i }); r * 100 + o.a }
fn f2<'a>(mut o: &'a S, v: &[&'a S], k: &[usize]) -> u64 { let r = two(&o.b, { o = v[k[1]]; 3 }); r * 100 + o.a }
fn f3<'a>(mut o: &'a S, v: &'a [S], k: &[usize]) -> u64 { let r = two(&o.b, { o = &v[k[0] + 1]; 3 }); r * 100 + o.a }
fn f4<'a>(mut o: &'a S, v: &[&'a S], i: usize) -> u64 { let r = (&o.b, { o = v[i + 1]; o.a }); *r.0 * 100 + r.1 + o.b }
fn f5<'a>(mut o: &'a S, v: &[&'a S], i: usize) -> bool { &o.b == { o = v[i + 1]; &o.b } }
fn f6<'a>(mut o: &'a S, v: &[&'a S], i: usize) -> u64 { let r = &o.b as *const u64 as usize ^ { o = v[i + 1]; &o.b as *const u64 as usize }; r as u64 % 7 + o.a }
fn f7(mut p: *const S, v: &[*const S], i: usize) -> u64 { unsafe { (*p).b * 10 + { p = v[i + 1]; (*p).b } + (*p).a } }
fn f8(mut p: *const S, v: &[usize], i: usize) -> u64 { let q = [S { a: 1, b: 2 }; 3]; let r = two(unsafe { &(*p).b }, { p = &q[v[i + 1]]; v[i] }); r + unsafe { (*p).a } }
fn main() {
    let s = [S { a: 1, b: 2 }, S { a: 3, b: 4 }, S { a: 5, b: 6 }]; let v = [&s[2], &s[1], &s[0]]; let k = [1usize, 0, 2];
    line(f1(&s[0], &v, 0)); line(f2(&s[1], &v, &k)); line(f3(&s[0], &s, &k)); line(f4(&s[0], &v, 0)); line(f5(&s[0], &v, 0) as u64);
    line(f6(&s[0], &[&s[0]; 3], 0)); line(f7(&s[0], &[&s[2], &s[1]], 0)); line(f8(&s[0], &k, 1));
}
