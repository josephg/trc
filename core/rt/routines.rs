// What the machines lack, in the language itself. tools/routines.sh compiles this and writes core/src/routines.rs, whose copies get
// into programs that need them. Each `fn` whose name begins with `rt_` is one; they may call each other, but nothing else.
#![allow(unused)]

/// `x % y`: the exact remainder. That of two `f32` is one again.
fn rt_fmod(x: f64, y: f64) -> f64 {
    let ux = unsafe { *(&x as *const f64 as *const u64) };
    let uy = unsafe { *(&y as *const f64 as *const u64) } & 0x7fff_ffff_ffff_ffff;
    let ax = ux & 0x7fff_ffff_ffff_ffff;
    if uy == 0 || uy > 0x7ff0_0000_0000_0000 || ax >= 0x7ff0_0000_0000_0000 { return (x * y) / (x * y); }
    if ax < uy { return x; }
    let (mut e, mut ey) = (ax >> 52, uy >> 52);
    let mut m = ax & 0xf_ffff_ffff_ffff; let mut my = uy & 0xf_ffff_ffff_ffff;
    if e == 0 { e = 1; } else { m |= 1 << 52; }
    if ey == 0 { ey = 1; } else { my |= 1 << 52; }
    m %= my;
    while e > ey && m != 0 { let s = if e.wrapping_sub(ey) > 11 { 11 } else { e.wrapping_sub(ey) }; m = (m << (s & 63)) % my; e = e.wrapping_sub(s); }
    if m != 0 {
        while m >> 52 == 0 && ey > 1 { m <<= 1; ey = ey.wrapping_sub(1); }
        if m >> 52 != 0 { m = m & 0xf_ffff_ffff_ffff | ey << 52; }
    }
    let r = m | ux & 0x8000_0000_0000_0000;
    unsafe { *(&r as *const u64 as *const f64) }
}


/// The high half of `a * b`, on machines that have no instruction for it.
fn rt_umulh(a: u64, b: u64) -> u64 {
    let (al, ah, bl, bh) = (a & 0xffff_ffff, a >> 32, b & 0xffff_ffff, b >> 32);
    let t = al.wrapping_mul(bl);
    let u = ah.wrapping_mul(bl).wrapping_add(t >> 32);
    let v = al.wrapping_mul(bh).wrapping_add(u & 0xffff_ffff);
    ah.wrapping_mul(bh).wrapping_add(u >> 32).wrapping_add(v >> 32)
}
/// `a * b`; these four panic as the operators do.
fn rt_mulu(a: u128, b: u128) -> u128 {
    let (al, ah, bl, bh) = (a as u64, (a >> 64) as u64, b as u64, (b >> 64) as u64);
    let r = (al as u128).wrapping_mul(bl as u128);
    if ah | bh == 0 { return r; }
    if ah != 0 && bh != 0 { rt_panic(0); }
    let p = if ah != 0 { (ah as u128).wrapping_mul(bl as u128) } else { (bh as u128).wrapping_mul(al as u128) };
    if (p >> 64) as u64 != 0 { rt_panic(0); }
    let h = (r >> 64) as u64 + p as u64;
    (h as u128) << 64 | r as u64 as u128
}
fn rt_muli(a: i128, b: i128) -> i128 {
    let (x, y) = (if a < 0 { 0u128.wrapping_sub(a as u128) } else { a as u128 }, if b < 0 { 0u128.wrapping_sub(b as u128) } else { b as u128 });
    let r = rt_mulu(x, y);
    // As the negative: there is one more of them.
    let r = 0u128.wrapping_sub(r) as i128;
    if r > 0 { rt_panic(0); }
    if (a < 0) != (b < 0) { r } else { -r }
}
fn rt_divu(a: u128, b: u128) -> u128 {
    let (al, ah, bl, bh) = (a as u64, (a >> 64) as u64, b as u64, (b >> 64) as u64);
    if bh == 0 {
        if ah == 0 { return (al / bl) as u128; }
        let q = ah / bl;
        return (q as u128) << 64 | rt_divlu(ah % bl, al, bl) as u128;
    }
    if ah < bh { return 0; }
    // An estimate from the top 64 bits of `b`, too large by 1 at most.
    let n = rt_clz(bh);
    let v = if n == 0 { bh } else { bh << n | bl >> (64 - n) };
    let mut q = rt_divlu(ah >> 1, ah << 63 | al >> 1, v) >> (63 - n);
    if q != 0 { q -= 1; }
    let r = a.wrapping_sub((q as u128).wrapping_mul(b));
    if r >= b { q += 1; }
    q as u128
}
fn rt_divi(a: i128, b: i128) -> i128 {
    let (x, y) = (if a < 0 { 0u128.wrapping_sub(a as u128) } else { a as u128 }, if b < 0 { 0u128.wrapping_sub(b as u128) } else { b as u128 });
    let q = rt_divu(x, y);
    if (a < 0) != (b < 0) { return 0u128.wrapping_sub(q) as i128; }
    if (q as i128) < 0 { rt_panic(0); }
    q as i128
}
fn rt_remu(a: u128, b: u128) -> u128 { a.wrapping_sub(rt_divu(a, b).wrapping_mul(b)) }
fn rt_remi(a: i128, b: i128) -> i128 {
    if b == -1 { let x = -a; return 0; }
    let (x, y) = (if a < 0 { 0u128.wrapping_sub(a as u128) } else { a as u128 }, if b < 0 { 0u128.wrapping_sub(b as u128) } else { b as u128 });
    let r = rt_remu(x, y);
    if a < 0 { 0u128.wrapping_sub(r) as i128 } else { r as i128 }
}
/// Shifts by less than 128.
fn rt_shl(a: u128, n: u64) -> u128 {
    let (l, h) = (a as u64, (a >> 64) as u64);
    if n == 0 { return a; }
    if n > 63 { return ((l << (n & 63)) as u128) << 64; }
    ((h << n | l >> (64 - n)) as u128) << 64 | (l << n) as u128
}
fn rt_shr(a: u128, n: u64) -> u128 {
    let (l, h) = (a as u64, (a >> 64) as u64);
    if n == 0 { return a; }
    if n > 63 { return (h >> (n & 63)) as u128; }
    ((h >> n) as u128) << 64 | (l >> n | h << (64 - n)) as u128
}
fn rt_sar(a: i128, n: u64) -> i128 {
    let (l, h) = (a as u64, (a >> 64) as i64);
    if n == 0 { return a; }
    if n > 63 { return (h >> (n & 63)) as i128; }
    (((h >> n) as u64 as u128) << 64 | (l >> n | (h as u64) << (64 - n)) as u128) as i128
}
/// Casts to floats: the top 64 bits, of which the last also tells whether anything below is set, are rounded by the machine.
fn rt_u2d(a: u128) -> f64 {
    if (a >> 64) as u64 == 0 { return a as u64 as f64; }
    let n = rt_clz((a >> 64) as u64);
    let b = a << n;
    let x = ((b >> 64) as u64 | (b as u64 != 0) as u64) as f64;
    let y = unsafe { *(&x as *const f64 as *const u64) }.wrapping_add(64u64.wrapping_sub(n) << 52);
    unsafe { *(&y as *const u64 as *const f64) }
}
fn rt_i2d(a: i128) -> f64 { if a < 0 { -rt_u2d(0u128.wrapping_sub(a as u128)) } else { rt_u2d(a as u128) } }
fn rt_u2s(a: u128) -> f32 {
    if (a >> 64) as u64 == 0 { return a as u64 as f32; }
    let n = rt_clz((a >> 64) as u64);
    let b = a << n;
    let x = ((b >> 64) as u64 | (b as u64 != 0) as u64) as f32;
    let y = unsafe { *(&x as *const f32 as *const u32) }.wrapping_add(64u32.wrapping_sub(n as u32) << 23);
    unsafe { *(&y as *const u32 as *const f32) }
}
fn rt_i2s(a: i128) -> f32 { if a < 0 { -rt_u2s(0u128.wrapping_sub(a as u128)) } else { rt_u2s(a as u128) } }
/// Casts from floats, which stop at the limits.
fn rt_d2u(x: f64) -> u128 {
    if !(x >= 1.0) { return 0; }
    if x >= 340282366920938463463374607431768211456.0 { return u128::MAX; }
    let b = unsafe { *(&x as *const f64 as *const u64) };
    let (e, m) = (b >> 52, b & 0xf_ffff_ffff_ffff | 1 << 52);
    if e < 1075 { (m >> (1075 - e)) as u128 } else { (m as u128) << (e - 1075) }
}
fn rt_d2i(x: f64) -> i128 {
    if x < 0.0 { let a = rt_d2u(-x); return if a >= 1 << 127 { i128::MIN } else { -(a as i128) }; }
    let a = rt_d2u(x); if a >= 1 << 127 { i128::MAX } else { a as i128 }
}
/// `h:l / v` for `h < v`, by halves of a digit (Knuth's algorithm D).
fn rt_divlu(h: u64, l: u64, v: u64) -> u64 {
    let s = rt_clz(v);
    let v = v << s;
    let (v1, v0) = (v >> 32, v & 0xffff_ffff);
    let u = if s == 0 { h } else { h << s | l >> (64 - s) };
    let l = l << s;
    let (l1, l0) = (l >> 32, l & 0xffff_ffff);
    let mut q1 = u / v1; let mut r = u % v1;
    while q1 >> 32 != 0 || q1.wrapping_mul(v0) > (r << 32 | l1) { q1 = q1.wrapping_sub(1); r = r.wrapping_add(v1); if r >> 32 != 0 { break; } }
    let u = (u << 32 | l1).wrapping_sub(q1.wrapping_mul(v));
    let mut q0 = u / v1; let mut r = u % v1;
    while q0 >> 32 != 0 || q0.wrapping_mul(v0) > (r << 32 | l0) { q0 = q0.wrapping_sub(1); r = r.wrapping_add(v1); if r >> 32 != 0 { break; } }
    (q1 << 32).wrapping_add(q0)
}
/// For 0: panics.
fn rt_panic(x: u64) { let y = x - 1; }
/// The number of zeros above the first one.
fn rt_clz(x: u64) -> u64 {
    let (mut x, mut n) = (x, 0u64);
    if x >> 32 == 0 { n = 32; x <<= 32; }
    if x >> 48 == 0 { n |= 16; x <<= 16; }
    if x >> 56 == 0 { n |= 8; x <<= 8; }
    if x >> 60 == 0 { n |= 4; x <<= 4; }
    if x >> 62 == 0 { n |= 2; x <<= 2; }
    if x >> 63 == 0 { n |= 1; }
    n
}
fn rt_bits(x: f64) -> u64 { unsafe { *(&x as *const f64 as *const u64) } }
fn rt_float(x: u64) -> f64 { unsafe { *(&x as *const u64 as *const f64) } }
// To a whole number, for targets without an instruction for it: down, up, to 0, to the nearest (if there are two: the even one, or that further from 0).
fn rt_floor(x: f64) -> f64 { let t = rt_trunc(x); if t > x { t - 1.0 } else { t } }
fn rt_ceil(x: f64) -> f64 { let t = rt_trunc(x); if t < x { t + 1.0 } else { t } }
fn rt_trunc(x: f64) -> f64 {
    let b = rt_bits(x);
    let e = b >> 52 & 2047;
    if e == 2047 { return x + x; }
    if e >= 1075 { return x; }
    rt_float(if e < 1023 { b & 1 << 63 } else { b & !(0xf_ffff_ffff_ffff >> (e - 1023)) })
}
fn rt_rint(x: f64) -> f64 {
    let b = rt_bits(x);
    let e = b >> 52 & 2047;
    if e == 2047 { return x + x; }
    if e >= 1075 { return x; }
    let s = b & 1 << 63;
    let c = rt_float(s | 0x4330_0000_0000_0000);
    rt_float(rt_bits(x + c - c) | s)
}
fn rt_round(x: f64) -> f64 { let t = rt_trunc(x); let d = x - t; if d >= 0.5 { t + 1.0 } else if d <= -0.5 { t - 1.0 } else { t } }

fn main() {}
