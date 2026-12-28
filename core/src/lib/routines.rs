// What the machines lack, in the language itself. tools/routines.sh compiles this and writes core/src/routines.rs,
// whose copies get into programs that need them. Each `fn` whose name begins with `rt_` is one; they may call each
// other, but nothing else.
#![allow(unused)]

/// `x % y`: the exact remainder. That of two `f32` is one again.
fn rt_fmod(x: f64, y: f64) -> f64 {
    let ux = unsafe { *(&x as *const f64 as *const u64) };
    let uy = unsafe { *(&y as *const f64 as *const u64) } & 0x7fff_ffff_ffff_ffff;
    let ax = ux & 0x7fff_ffff_ffff_ffff;
    if uy == 0 || uy > 0x7ff0_0000_0000_0000 || ax >= 0x7ff0_0000_0000_0000 {
        return (x * y) / (x * y);
    }
    if ax < uy {
        return x;
    }
    let (mut e, mut ey) = (ax >> 52, uy >> 52);
    let mut m = ax & 0xf_ffff_ffff_ffff;
    let mut my = uy & 0xf_ffff_ffff_ffff;
    if e == 0 {
        e = 1;
    } else {
        m |= 1 << 52;
    }
    if ey == 0 {
        ey = 1;
    } else {
        my |= 1 << 52;
    }
    m %= my;
    while e > ey && m != 0 {
        let s = if e.wrapping_sub(ey) > 11 {
            11
        } else {
            e.wrapping_sub(ey)
        };
        m = (m << (s & 63)) % my;
        e = e.wrapping_sub(s);
    }
    if m != 0 {
        while m >> 52 == 0 && ey > 1 {
            m <<= 1;
            ey = ey.wrapping_sub(1);
        }
        if m >> 52 != 0 {
            m = m & 0xf_ffff_ffff_ffff | ey << 52;
        }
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
/// `a * b`; these four panic as the operators do. What says where is the call of the first of them, so they have to be
/// `track_caller`.
#[track_caller]
fn rt_mulu(a: u128, b: u128) -> u128 {
    let (al, ah, bl, bh) = (a as u64, (a >> 64) as u64, b as u64, (b >> 64) as u64);
    let r = (al as u128).wrapping_mul(bl as u128);
    if ah | bh == 0 {
        return r;
    }
    if ah != 0 && bh != 0 {
        rt_panic(0);
    }
    let p = if ah != 0 {
        (ah as u128).wrapping_mul(bl as u128)
    } else {
        (bh as u128).wrapping_mul(al as u128)
    };
    if (p >> 64) as u64 != 0 {
        rt_panic(0);
    }
    let h = (r >> 64) as u64 + p as u64;
    (h as u128) << 64 | r as u64 as u128
}
#[track_caller]
fn rt_muli(a: i128, b: i128) -> i128 {
    let (x, y) = (
        if a < 0 {
            0u128.wrapping_sub(a as u128)
        } else {
            a as u128
        },
        if b < 0 {
            0u128.wrapping_sub(b as u128)
        } else {
            b as u128
        },
    );
    let r = rt_mulu(x, y);
    // As the negative: there is one more of them.
    let r = 0u128.wrapping_sub(r) as i128;
    if r > 0 {
        rt_panic(0);
    }
    if (a < 0) != (b < 0) {
        r
    } else {
        -r
    }
}
#[track_caller]
fn rt_divu(a: u128, b: u128) -> u128 {
    let (al, ah, bl, bh) = (a as u64, (a >> 64) as u64, b as u64, (b >> 64) as u64);
    if bh == 0 {
        if ah == 0 {
            return (al / bl) as u128;
        }
        let q = ah / bl;
        return (q as u128) << 64 | rt_divlu(ah % bl, al, bl) as u128;
    }
    if ah < bh {
        return 0;
    }
    // An estimate from the top 64 bits of `b`, too large by 1 at most.
    let n = rt_clz(bh);
    let v = if n == 0 { bh } else { bh << n | bl >> (64 - n) };
    let mut q = rt_divlu(ah >> 1, ah << 63 | al >> 1, v) >> (63 - n);
    if q != 0 {
        q -= 1;
    }
    let r = a.wrapping_sub((q as u128).wrapping_mul(b));
    if r >= b {
        q += 1;
    }
    q as u128
}
#[track_caller]
fn rt_divi(a: i128, b: i128) -> i128 {
    let (x, y) = (
        if a < 0 {
            0u128.wrapping_sub(a as u128)
        } else {
            a as u128
        },
        if b < 0 {
            0u128.wrapping_sub(b as u128)
        } else {
            b as u128
        },
    );
    let q = rt_divu(x, y);
    if (a < 0) != (b < 0) {
        return 0u128.wrapping_sub(q) as i128;
    }
    if (q as i128) < 0 {
        rt_panic(0);
    }
    q as i128
}
#[track_caller]
fn rt_remu(a: u128, b: u128) -> u128 {
    a.wrapping_sub(rt_divu(a, b).wrapping_mul(b))
}
#[track_caller]
fn rt_remi(a: i128, b: i128) -> i128 {
    if b == -1 {
        let x = -a;
        return 0;
    }
    let (x, y) = (
        if a < 0 {
            0u128.wrapping_sub(a as u128)
        } else {
            a as u128
        },
        if b < 0 {
            0u128.wrapping_sub(b as u128)
        } else {
            b as u128
        },
    );
    let r = rt_remu(x, y);
    if a < 0 {
        0u128.wrapping_sub(r) as i128
    } else {
        r as i128
    }
}
/// Shifts by less than 128.
fn rt_shl(a: u128, n: u64) -> u128 {
    let (l, h) = (a as u64, (a >> 64) as u64);
    if n == 0 {
        return a;
    }
    if n > 63 {
        return ((l << (n & 63)) as u128) << 64;
    }
    ((h << n | l >> (64 - n)) as u128) << 64 | (l << n) as u128
}
fn rt_shr(a: u128, n: u64) -> u128 {
    let (l, h) = (a as u64, (a >> 64) as u64);
    if n == 0 {
        return a;
    }
    if n > 63 {
        return (h >> (n & 63)) as u128;
    }
    ((h >> n) as u128) << 64 | (l >> n | h << (64 - n)) as u128
}
fn rt_sar(a: i128, n: u64) -> i128 {
    let (l, h) = (a as u64, (a >> 64) as i64);
    if n == 0 {
        return a;
    }
    if n > 63 {
        return (h >> (n & 63)) as i128;
    }
    (((h >> n) as u64 as u128) << 64 | (l >> n | (h as u64) << (64 - n)) as u128) as i128
}
/// Casts to floats: the top 64 bits, of which the last also tells whether anything below is set, are rounded by the
/// machine.
fn rt_u2d(a: u128) -> f64 {
    if (a >> 64) as u64 == 0 {
        return a as u64 as f64;
    }
    let n = rt_clz((a >> 64) as u64);
    let b = a << n;
    let x = ((b >> 64) as u64 | (b as u64 != 0) as u64) as f64;
    let y = unsafe { *(&x as *const f64 as *const u64) }.wrapping_add(64u64.wrapping_sub(n) << 52);
    unsafe { *(&y as *const u64 as *const f64) }
}
fn rt_i2d(a: i128) -> f64 {
    if a < 0 {
        -rt_u2d(0u128.wrapping_sub(a as u128))
    } else {
        rt_u2d(a as u128)
    }
}
fn rt_u2s(a: u128) -> f32 {
    if (a >> 64) as u64 == 0 {
        return a as u64 as f32;
    }
    let n = rt_clz((a >> 64) as u64);
    let b = a << n;
    let x = ((b >> 64) as u64 | (b as u64 != 0) as u64) as f32;
    let y = unsafe { *(&x as *const f32 as *const u32) }.wrapping_add(64u32.wrapping_sub(n as u32) << 23);
    unsafe { *(&y as *const u32 as *const f32) }
}
fn rt_i2s(a: i128) -> f32 {
    if a < 0 {
        -rt_u2s(0u128.wrapping_sub(a as u128))
    } else {
        rt_u2s(a as u128)
    }
}
/// Casts from floats, which stop at the limits.
fn rt_d2u(x: f64) -> u128 {
    if !(x >= 1.0) {
        return 0;
    }
    if x >= 340282366920938463463374607431768211456.0 {
        return u128::MAX;
    }
    let b = unsafe { *(&x as *const f64 as *const u64) };
    let (e, m) = (b >> 52, b & 0xf_ffff_ffff_ffff | 1 << 52);
    if e < 1075 {
        (m >> (1075 - e)) as u128
    } else {
        (m as u128) << (e - 1075)
    }
}
fn rt_d2i(x: f64) -> i128 {
    if x < 0.0 {
        let a = rt_d2u(-x);
        return if a >= 1 << 127 { i128::MIN } else { -(a as i128) };
    }
    let a = rt_d2u(x);
    if a >= 1 << 127 {
        i128::MAX
    } else {
        a as i128
    }
}
/// `h:l / v` for `h < v`, by halves of a digit (Knuth's algorithm D).
#[track_caller]
fn rt_divlu(h: u64, l: u64, v: u64) -> u64 {
    let s = rt_clz(v);
    let v = v << s;
    let (v1, v0) = (v >> 32, v & 0xffff_ffff);
    let u = if s == 0 { h } else { h << s | l >> (64 - s) };
    let l = l << s;
    let (l1, l0) = (l >> 32, l & 0xffff_ffff);
    let mut q1 = u / v1;
    let mut r = u % v1;
    while q1 >> 32 != 0 || q1.wrapping_mul(v0) > (r << 32 | l1) {
        q1 = q1.wrapping_sub(1);
        r = r.wrapping_add(v1);
        if r >> 32 != 0 {
            break;
        }
    }
    let u = (u << 32 | l1).wrapping_sub(q1.wrapping_mul(v));
    let mut q0 = u / v1;
    let mut r = u % v1;
    while q0 >> 32 != 0 || q0.wrapping_mul(v0) > (r << 32 | l0) {
        q0 = q0.wrapping_sub(1);
        r = r.wrapping_add(v1);
        if r >> 32 != 0 {
            break;
        }
    }
    (q1 << 32).wrapping_add(q0)
}
/// For 0: panics.
#[track_caller]
fn rt_panic(x: u64) {
    let y = x - 1;
}
/// The number of zeros above the first one.
fn rt_clz(x: u64) -> u64 {
    let (mut x, mut n) = (x, 0u64);
    if x >> 32 == 0 {
        n = 32;
        x <<= 32;
    }
    if x >> 48 == 0 {
        n |= 16;
        x <<= 16;
    }
    if x >> 56 == 0 {
        n |= 8;
        x <<= 8;
    }
    if x >> 60 == 0 {
        n |= 4;
        x <<= 4;
    }
    if x >> 62 == 0 {
        n |= 2;
        x <<= 2;
    }
    if x >> 63 == 0 {
        n |= 1;
    }
    n
}
fn rt_bits(x: f64) -> u64 {
    unsafe { *(&x as *const f64 as *const u64) }
}
fn rt_float(x: u64) -> f64 {
    unsafe { *(&x as *const u64 as *const f64) }
}
// To a whole number, for targets without an instruction for it: down, up, to 0, to the nearest (if there are two: the
// even one, or that further from 0).
fn rt_floor(x: f64) -> f64 {
    let t = rt_trunc(x);
    if t > x {
        t - 1.0
    } else {
        t
    }
}
fn rt_ceil(x: f64) -> f64 {
    let t = rt_trunc(x);
    if t < x {
        t + 1.0
    } else {
        t
    }
}
fn rt_trunc(x: f64) -> f64 {
    let b = rt_bits(x);
    let e = b >> 52 & 2047;
    if e == 2047 {
        return x + x;
    }
    if e >= 1075 {
        return x;
    }
    rt_float(if e < 1023 {
        b & 1 << 63
    } else {
        b & !(0xf_ffff_ffff_ffff >> (e - 1023))
    })
}
fn rt_rint(x: f64) -> f64 {
    let b = rt_bits(x);
    let e = b >> 52 & 2047;
    if e == 2047 {
        return x + x;
    }
    if e >= 1075 {
        return x;
    }
    let s = b & 1 << 63;
    let c = rt_float(s | 0x4330_0000_0000_0000);
    rt_float(rt_bits(x + c - c) | s)
}
fn rt_round(x: f64) -> f64 {
    let t = rt_trunc(x);
    let d = x - t;
    if d >= 0.5 {
        t + 1.0
    } else if d <= -0.5 {
        t - 1.0
    } else {
        t
    }
}

fn main() {}

// What a panic prints; core/src/places.rs makes the table and says what is in it, link.rs the code that calls
// `rt_report`.
/// The address `n` bytes behind `p`.
macro_rules! at {
    ($p:expr, $n:expr, $t:ty) => {
        (($p as usize).wrapping_add($n as usize) as $t)
    };
}
/// The text to write is at `o`: its length, the address of `write`, room for 512 bytes.
unsafe fn rt_flush(o: *mut u64) {
    let f = *(at!(o, 8, *mut u64) as *const extern "C" fn(i32, *const u8, u64) -> i64);
    f(2, at!(o, 16, *const u8), *o);
    *o = 0;
}
unsafe fn rt_text(o: *mut u64, p: *const u8, n: u64) {
    let mut i = 0u64;
    while i != n {
        if *o == 512 {
            rt_flush(o);
        }
        *at!(o, (*o).wrapping_add(16), *mut u8) = *at!(p, i, *const u8);
        *o = (*o).wrapping_add(1);
        i = i.wrapping_add(1);
    }
}
unsafe fn rt_number(o: *mut u64, v: u64) {
    let mut d = 1u64;
    while v / d > 9 {
        d = d.wrapping_mul(10);
    }
    while d != 0 {
        let c = (v / d % 10) as u8 | 48;
        rt_text(o, &c, 1);
        d /= 10;
    }
}
/// The number at `*p`, and steps over it.
unsafe fn rt_next(p: *mut *const u8) -> u64 {
    let (mut v, mut s) = (0u64, 0u64);
    loop {
        let b = **p;
        *p = at!(*p, 1, *const u8);
        v |= (b as u64 & 127) << (s & 63);
        s = s.wrapping_add(7);
        if b < 128 {
            return v;
        }
    }
}
/// The operand that is described at `*p`; `r`: the registers, or null: steps over it.
unsafe fn rt_operand(p: *mut *const u8, r: *const u64, sp: u64) -> u64 {
    let k = rt_next(p);
    let n = if k == 64 || k == 65 { rt_next(p) } else { 0 };
    if r as usize == 0 || k == 66 {
        return 0;
    }
    if k < 64 {
        return *at!(r, k << 3, *const u64);
    }
    if k == 64 {
        *(sp.wrapping_add(n) as usize as *const u64)
    } else {
        n
    }
}
/// `v` as a value of the type `ty` of the compiler.
unsafe fn rt_value(o: *mut u64, v: u64, ty: u8) {
    if ty == 64 {
        let mut s = 0u64;
        while v >> (s & 63) > 15 {
            s = s.wrapping_add(4);
        }
        loop {
            let d = (v >> (s & 63)) as u8 & 15;
            let c = if d < 10 { d | 48 } else { d.wrapping_add(87) };
            rt_text(o, &c, 1);
            if s == 0 {
                return;
            }
            s = s.wrapping_sub(4);
        }
    }
    if ty == 2 {
        // "true", "false"
        let t = if v & 1 != 0 { 0x65757274u64 } else { 0x65736c6166 };
        return rt_text(o, &t as *const u64 as *const u8, 5 - (v & 1));
    }
    let v = if ty == 5 {
        v as i8 as i64 as u64
    } else if ty == 6 {
        v as i16 as i64 as u64
    } else if ty == 7 {
        v as i32 as i64 as u64
    } else if ty == 10 {
        v as u8 as u64
    } else if ty == 11 {
        v as u16 as u64
    } else if ty == 12 {
        v as u32 as u64
    } else {
        v
    };
    if ty < 10 && (v as i64) < 0 {
        let c = 45u8;
        rt_text(o, &c, 1);
        return rt_number(o, 0u64.wrapping_sub(v));
    }
    rt_number(o, v)
}
/// Text `n` of the list at `p`.
unsafe fn rt_nth(p: *const u8, n: u64) -> *const u8 {
    let (mut p, mut n) = (p, n);
    while n != 0 {
        let l = rt_next(&mut p);
        p = at!(p, l, *const u8);
        n = n.wrapping_sub(1);
    }
    p
}
/// Writes that text, with the operands in place of 1 and 2.
unsafe fn rt_say(o: *mut u64, p: *const u8, n: u64, x: u64, y: u64, ty: u8) {
    let mut p = rt_nth(p, n);
    let mut l = rt_next(&mut p);
    let (mut x, mut y, mut ty) = (x, y, ty);
    if ty == 65 {
        // See `places::pn::ALIGN`. Back to the left until all of `y` is set; `y` is then what that is a multiple of.
        let mut a = 1u64;
        x = x.wrapping_add(1);
        y |= 1;
        while y >> 63 == 0 {
            y = y << 1 | 1;
            x = x << 1 | x >> 63;
            a <<= 1;
        }
        y = a;
        ty = 64;
    }
    while l != 0 {
        let c = *p;
        if c < 3 {
            rt_value(o, if c == 1 { x } else { y }, ty);
        } else {
            rt_text(o, p, 1);
        }
        p = at!(p, 1, *const u8);
        l = l.wrapping_sub(1);
    }
}
/// The end of a message.
unsafe fn rt_note(o: *mut u64, texts: *const u8, state: *mut u8) {
    let said = at!(state, 1, *mut u8);
    if *said == 0 {
        rt_say(o, texts, 28, 0, 0, 0);
        *said = 1;
    } else {
        let nl = 10u8;
        rt_text(o, &nl, 1);
    }
    rt_flush(o);
}
/// Called for the code that ends at `pc`, where the stack pointer was `sp` and the registers were what is at `regs`;
/// `t`: the table. Prints what it has to say, unless `state` is odd: then that code has called `panic::locate`, whose
/// argument `out` is in the first register, and the place of its caller goes to `out`, or if that is null the beginning
/// of a message is printed; what goes on without a record then has written the rest. Gives 1 if there is a panic
/// already, or if this one ends the program. With `state | 2` nothing is printed: `write` gets 0 as a sign that there
/// is something, then the message, then with -1 for the file 6 words: where the name of the file is and its length,
/// line and column, the text if the message is one that stays, its length, and 1 if it is always the same, 2 more if
/// nobody can catch the panic. `state`: a byte each for whether a panic is being written and whether the note has been,
/// which comes once.
unsafe fn rt_report(regs: *const u64, pc: u64, sp: u64, t: *const u8, write: u64, state: u64) -> u32 {
    let base = t as usize as u64;
    let head = t as *const u32;
    let arm = *at!(t, 12, *const u32) == 0;
    let (asks, gives) = (state & 1 != 0, state & 2 != 0);
    let state = (state & !3) as usize as *mut u8;
    let out = *at!(regs, if arm { 0 } else { 56 }, *const u64);
    let texts = at!(t, *at!(t, 4, *const u32), *const u8);
    let (mut at, mut st, mut fp) = (pc, sp, *at!(regs, 232, *const u64));
    let (mut kind, mut what) = (0u8, t);
    let (mut file, mut line, mut col) = (0u32, 0u64, 0u64);
    let (mut first, mut over) = (true, false);
    // The place of the last fn that tells that of its caller, if it is known.
    let (mut dfile, mut dline, mut dcol) = (0u32, 0u64, 0u64);
    let mut lost = false;
    let mut buf = [0u64; 66];
    let o = &mut buf as *mut [u64; 66] as *mut u64;
    *at!(o, 8, *mut u64) = write;
    loop {
        // The last part that begins more than `d` before the table.
        let d = base.wrapping_sub(at);
        let (mut lo, mut hi) = (0u32, *head);
        while lo != hi {
            let m = lo.wrapping_add(hi) >> 1;
            if *at!(t, 16 + m as usize * 12, *const u32) as u64 > d {
                lo = m.wrapping_add(1);
            } else {
                hi = m;
            }
        }
        if lo == 0 {
            lost = true;
            break;
        }
        let e = at!(t, 4 + lo as usize * 12, *const u32);
        let flags = *at!(e, 8, *const u32);
        let mut r = at!(t, *at!(e, 4, *const u32), *const u8);
        let end = at!(t, *at!(e, 16, *const u32), *const u8);
        let up = if flags & 1 != 0 { rt_next(&mut r) } else { 0 };
        let mut l = 0u64;
        let (mut nline, mut ncol) = (0u64, 0u64);
        if flags & 5 == 1 {
            l = rt_next(&mut r);
            nline = l;
            ncol = rt_next(&mut r);
        }
        if flags & 4 != 0 {
            if flags & 8 != 0 && first {
                over = true;
            }
        } else if !(first && asks) {
            let mut a = base.wrapping_sub(*e as u64);
            let mut found = false;
            while r != end && !found {
                a = a.wrapping_add(rt_next(&mut r));
                let k = *r;
                r = at!(r, 1, *const u8);
                let z = rt_next(&mut r);
                l = l.wrapping_add(z >> 1 ^ 0u64.wrapping_sub(z & 1));
                let c = rt_next(&mut r);
                if a == at {
                    found = true;
                    line = l;
                    col = c;
                    file = flags >> 4;
                    if what == t {
                        what = r;
                        kind = k;
                    }
                } else if k >= 12 && k <= 17 {
                    if k > 15 {
                        r = at!(r, 1, *const u8);
                    }
                    rt_operand(&mut r, 0 as *const u64, 0);
                    rt_operand(&mut r, 0 as *const u64, 0);
                } else if k == 22 || k == 23 {
                    rt_operand(&mut r, 0 as *const u64, 0);
                    rt_operand(&mut r, 0 as *const u64, 0);
                } else if k == 18 || k == 19 {
                    let n = rt_next(&mut r);
                    r = at!(r, n, *const u8);
                }
            }
            if !found {
                if what == t && !asks {
                    if !gives && *state != 0 {
                        rt_note(o, texts, state);
                    }
                    return 0;
                }
                lost = true;
                break;
            }
        }
        if flags & 1 == 0 {
            break;
        }
        if flags & 4 == 0 {
            dfile = flags >> 4;
            dline = nline;
            dcol = ncol;
        }
        if arm {
            if flags & 2 != 0 && first {
                at = *(st as usize as *const u64);
            } else {
                let f = fp as usize as *const u64;
                at = *at!(f, 8, *const u64);
                fp = *f;
            }
        } else {
            let f = st.wrapping_add(up);
            at = *(f as usize as *const u64);
            st = f.wrapping_add(8);
        }
        first = false;
    }
    // It was called through a pointer.
    if lost && dline != 0 {
        file = dfile;
        line = dline;
        col = dcol;
    }
    let mut name = rt_nth(at!(t, *at!(t, 8, *const u32), *const u8), file as u64);
    let nn = rt_next(&mut name);
    if asks && out != 0 {
        let p = out as usize as *mut u64;
        *p = name as usize as u64;
        *at!(p, 8, *mut u64) = nn;
        *at!(p, 16, *mut u64) = line | col << 32;
        return 0;
    }
    let again = !gives && *state != 0;
    if !gives {
        *state = 1;
    } else {
        let f = *(at!(o, 8, *mut u64) as *const extern "C" fn(i32, *const u8, u64) -> i64);
        f(0, t, 0);
    }
    let (colon, nl) = (58u8, 10u8);
    if !gives {
        if again {
            let s = 0x2064656b63696e61u64;
            let c = 112u8;
            rt_text(o, &c, 1);
            rt_text(o, &s as *const u64 as *const u8, 8);
            let s = 0x207461u32;
            rt_text(o, &s as *const u32 as *const u8, 3);
        } else {
            rt_say(o, texts, 26, 0, 0, 0);
        }
        rt_text(o, name, nn);
        rt_text(o, &colon, 1);
        rt_number(o, line);
        rt_text(o, &colon, 1);
        rt_number(o, col);
        rt_say(o, texts, 27, 0, 0, 0);
    }
    let mut place = [0u64; 6];
    place[0] = name as usize as u64;
    place[1] = nn;
    place[2] = line | col << 32;
    if !asks {
        if kind == 18 || kind == 19 {
            if kind == 19 {
                rt_say(o, texts, 19, 0, 0, 0);
            }
            let n = rt_next(&mut what);
            rt_text(o, what, n);
            place[5] = 1;
            if kind == 18 {
                place[3] = what as usize as u64;
                place[4] = n;
            }
        } else if kind < 12 || kind == 20 || kind == 21 {
            let k = if over && (kind == 9 || kind == 10) {
                kind as u64 - 2
            } else {
                kind as u64
            };
            rt_say(o, texts, k, 0, 0, 0);
            let mut t = rt_nth(texts, k);
            let n = rt_next(&mut t);
            place[5] = 1;
            place[3] = t as usize as u64;
            place[4] = n;
        } else if !again {
            let ty = if kind == 22 {
                65
            } else if kind == 23 {
                64
            } else if kind > 15 {
                let y = *what;
                what = at!(what, 1, *const u8);
                y
            } else {
                0
            };
            let x = rt_operand(&mut what, regs, sp);
            let y = rt_operand(&mut what, regs, sp);
            // Null.
            let kind = if kind == 22 && x == !0u64 {
                (y as u8 & 1).wrapping_add(20)
            } else {
                kind
            };
            rt_say(o, texts, kind as u64, x, y, if ty == 0 { 14 } else { ty });
        }
    }
    // Nobody can catch it.
    let ends = !asks && kind > 19;
    if gives {
        if ends {
            place[5] |= 2;
        }
        rt_flush(o);
        let f = *(at!(o, 8, *mut u64) as *const extern "C" fn(i32, *const u8, u64) -> i64);
        f(-1, &place as *const [u64; 6] as *const u8, 48);
        return 0;
    }
    if again {
        rt_say(o, texts, 29, 0, 0, 0);
        rt_flush(o);
    } else if !asks {
        rt_note(o, texts, state);
    } else {
        rt_flush(o);
    }
    if ends && !again {
        rt_say(o, texts, 30, 0, 0, 0);
        rt_flush(o);
    }
    (again || ends) as u32
}
