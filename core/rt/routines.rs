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

fn main() {}
