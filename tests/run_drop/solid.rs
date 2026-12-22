// Values with a `drop` of their own whose fields are mentioned, moved on some paths only; what counts as the first use in a closure.
extern "C" { fn putchar(c: i32) -> i32; }
fn w(c: u8) { unsafe { putchar(c as i32); } }
fn num(n: i32) { if n >= 10 { num(n / 10); } w(48 + (n % 10) as u8); }
static mut ON: bool = false;
fn c() -> bool { unsafe { ON = !ON; ON } }
struct D(i32);
impl Drop for D { fn drop(&mut self) { num(self.0); w(b' '); } }
struct P { a: D, b: D }
struct Q { x: D, n: i32 }
impl Drop for Q { fn drop(&mut self) { w(b'q'); num(self.n); w(b' '); } }
enum K { A(D), B(D, i32), C }
impl Drop for K { fn drop(&mut self) { w(b'k'); } }
fn eat<T>(_t: T) { w(b'e'); }
fn go<F: FnOnce()>(f: F) { f(); w(b'|'); }
fn t0() { let q = Q { x: D(20), n: 21 }; if c() { eat(q); } else { num(q.x.0); } }
fn t1() { let q = Q { x: D(20), n: 21 }; go(|| { if c() { eat(q); } else { num(q.x.0); } }); }
fn t2() { let q = Q { x: D(20), n: 21 }; go(move || { if c() { eat(q); } else { num(q.x.0); } }); }
fn t3() { let q = Q { x: D(20), n: 21 }; if c() { eat(q); } else { let _y = &q.x; } }
fn t4() { let q = Q { x: D(20), n: 21 }; go(|| { if c() { eat(q); } else { let _y = &q.x; } }); }
fn t5() { let q = Q { x: D(20), n: 21 }; go(move || { if c() { eat(q); } else { let _y = &q.x; } }); }
fn t6() { let q = Q { x: D(20), n: 21 }; let mut q = q; q.x.0 = 6; if c() { eat(q); } }
fn t7() { let q = Q { x: D(20), n: 21 }; go(|| { let mut q = q; q.x.0 = 6; if c() { eat(q); } }); }
fn t8() { let q = Q { x: D(20), n: 21 }; go(move || { let mut q = q; q.x.0 = 6; if c() { eat(q); } }); }
fn t9() { let q = Q { x: D(20), n: 21 }; let mut q = q; q.x = D(33); if c() { eat(q); q = Q { x: D(34), n: 35 }; } if c() { eat(q); } }
fn t10() { let q = Q { x: D(20), n: 21 }; go(|| { let mut q = q; q.x = D(33); if c() { eat(q); q = Q { x: D(34), n: 35 }; } if c() { eat(q); } }); }
fn t11() { let q = Q { x: D(20), n: 21 }; go(move || { let mut q = q; q.x = D(33); if c() { eat(q); q = Q { x: D(34), n: 35 }; } if c() { eat(q); } }); }
fn t12() { let q = Q { x: D(20), n: 21 }; if let Q { x: D(20), .. } = q { eat(q); } }
fn t13() { let q = Q { x: D(20), n: 21 }; go(|| { if let Q { x: D(20), .. } = q { eat(q); } }); }
fn t14() { let q = Q { x: D(20), n: 21 }; go(move || { if let Q { x: D(20), .. } = q { eat(q); } }); }
fn t15() { let k = K::A(D(41)); if let K::A(d) = &k { num(d.0); } else { eat(k); } }
fn t16() { let k = K::A(D(41)); go(|| { if let K::A(d) = &k { num(d.0); } else { eat(k); } }); }
fn t17() { let k = K::A(D(41)); match &k { K::B(d, _) => num(d.0), _ => if c() { eat(k); } } }
fn t18() { let k = K::A(D(41)); go(|| { match &k { K::B(d, _) => num(d.0), _ => if c() { eat(k); } } }); }
fn t19() { let k = K::A(D(41)); match k { K::B(D(9), 3) => {} _ => if c() { eat(k); } } }
fn t20() { let k = K::A(D(41)); go(|| { match k { K::B(D(9), 3) => {} _ => if c() { eat(k); } } }); }
fn t21() { let k = K::B(D(42), 3); if let K::A(d) = &k { num(d.0); } else { eat(k); } }
fn t22() { let k = K::B(D(42), 3); go(|| { if let K::A(d) = &k { num(d.0); } else { eat(k); } }); }
fn t23() { let k = K::B(D(42), 3); match &k { K::B(d, _) => num(d.0), _ => if c() { eat(k); } } }
fn t24() { let k = K::B(D(42), 3); go(|| { match &k { K::B(d, _) => num(d.0), _ => if c() { eat(k); } } }); }
fn t25() { let k = K::B(D(42), 3); match k { K::B(D(9), 3) => {} _ => if c() { eat(k); } } }
fn t26() { let k = K::B(D(42), 3); go(|| { match k { K::B(D(9), 3) => {} _ => if c() { eat(k); } } }); }
fn t27() { let k = K::C; if let K::A(d) = &k { num(d.0); } else { eat(k); } }
fn t28() { let k = K::C; go(|| { if let K::A(d) = &k { num(d.0); } else { eat(k); } }); }
fn t29() { let k = K::C; match &k { K::B(d, _) => num(d.0), _ => if c() { eat(k); } } }
fn t30() { let k = K::C; go(|| { match &k { K::B(d, _) => num(d.0), _ => if c() { eat(k); } } }); }
fn t31() { let k = K::C; match k { K::B(D(9), 3) => {} _ => if c() { eat(k); } } }
fn t32() { let k = K::C; go(|| { match k { K::B(D(9), 3) => {} _ => if c() { eat(k); } } }); }
fn t33() { let a = P { a: D(1), b: D(2) }; let b = P { a: D(3), b: D(4) }; let e = K::A(D(5)); go(|| { let _ = a; if c() { eat(b); } if c() { eat(e); } if c() { eat(a); } }); }
fn t34() { let a = P { a: D(1), b: D(2) }; let b = P { a: D(3), b: D(4) }; let e = K::A(D(5)); go(|| { let P { .. } = a; if c() { eat(b); } if c() { eat(e); } if c() { eat(a); } }); }
fn t35() { let a = P { a: D(1), b: D(2) }; let b = P { a: D(3), b: D(4) }; let e = K::A(D(5)); go(|| { match e { _ => {} } if c() { eat(b); } if c() { eat(e); } if c() { eat(a); } }); }
fn t36() { let a = P { a: D(1), b: D(2) }; let b = P { a: D(3), b: D(4) }; let e = K::A(D(5)); go(|| { match e { K::C => {} _ => {} } if c() { eat(b); } if c() { eat(e); } if c() { eat(a); } }); }
fn t37() { let a = P { a: D(1), b: D(2) }; let b = P { a: D(3), b: D(4) }; let e = K::A(D(5)); go(|| { let _y = &a.b; if c() { eat(b); } if c() { eat(e); } if c() { eat(a); } }); }
fn t38() { let a = P { a: D(1), b: D(2) }; let b = P { a: D(3), b: D(4) }; let e = K::A(D(5)); go(|| { match a.a { D(4) => {} _ => {} } if c() { eat(b); } if c() { eat(e); } if c() { eat(a); } }); }
fn main() {
    let mut i = 0;
    while i < 2 {
        i += 1;
        t0(); w(b'\n');
        t1(); w(b'\n');
        t2(); w(b'\n');
        t3(); w(b'\n');
        t4(); w(b'\n');
        t5(); w(b'\n');
        t6(); w(b'\n');
        t7(); w(b'\n');
        t8(); w(b'\n');
        t9(); w(b'\n');
        t10(); w(b'\n');
        t11(); w(b'\n');
        t12(); w(b'\n');
        t13(); w(b'\n');
        t14(); w(b'\n');
        t15(); w(b'\n');
        t16(); w(b'\n');
        t17(); w(b'\n');
        t18(); w(b'\n');
        t19(); w(b'\n');
        t20(); w(b'\n');
        t21(); w(b'\n');
        t22(); w(b'\n');
        t23(); w(b'\n');
        t24(); w(b'\n');
        t25(); w(b'\n');
        t26(); w(b'\n');
        t27(); w(b'\n');
        t28(); w(b'\n');
        t29(); w(b'\n');
        t30(); w(b'\n');
        t31(); w(b'\n');
        t32(); w(b'\n');
        t33(); w(b'\n');
        t34(); w(b'\n');
        t35(); w(b'\n');
        t36(); w(b'\n');
        t37(); w(b'\n');
        t38(); w(b'\n');
        c();
    }
}
