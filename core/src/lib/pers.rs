// What the unwinder calls for each frame of ours: the inside of a module `pers_`, which main.rs writes around it, with
// `stuck` and the `_Unwind_*` that this needs in scope. Fns with `__` in front are known to the compiler. Design:
// docs/design/unwind.md.
/// Runs one drop on the way up. Another panic may not get out of that: it says so.
extern "C" fn __unwind_drop(f: unsafe fn(*mut u8), p: *mut u8) {
    unsafe {
        f(p);
    }
}
// What core/src/unwind.rs writes.
unsafe fn var(p: &mut *const u8) -> usize {
    let (mut v, mut sh) = (0, 0);
    loop {
        let b = unsafe { **p };
        *p = p.wrapping_add(1);
        v |= (b as usize & 127) << sh;
        if b < 128 {
            return v;
        }
        sh += 7;
    }
}
unsafe fn sig(p: &mut *const u8) -> usize {
    let v = unsafe { var(p) };
    v >> 1 ^ 0usize.wrapping_sub(v & 1)
}
unsafe fn byte(p: &mut *const u8) -> usize {
    let b = unsafe { **p };
    *p = p.wrapping_add(1);
    b as usize
}
/// An address; if not `on`, only gets behind it. Rows number rbp 5 as instructions do, the unwinder 6.
unsafe fn spot(p: &mut *const u8, c: *mut u8, on: bool) -> usize {
    unsafe {
        let r = byte(p);
        let n = byte(p);
        let mut a = if r == 0 {
            _Unwind_GetCFA(c)
        } else {
            _Unwind_GetGR(
                c,
                if cfg!(target_arch = "x86_64") && r == 6 {
                    6
                } else {
                    r as i32 - 1
                },
            )
        }
        .wrapping_add(sig(p));
        for _ in 1..n {
            let o = sig(p);
            if on {
                a = (*(a as *const usize)).wrapping_add(o);
            }
        }
        a
    }
}
unsafe fn glue(p: &mut *const u8) -> unsafe fn(*mut u8) {
    unsafe {
        let d = (*p as *const i32).read_unaligned() as isize as usize;
        crate::mem::transmute((*p as usize).wrapping_add(d))
    }
}
/// Does all that is due in frame `c`, whose rows are at `p`.
unsafe fn run(mut p: *const u8, c: *mut u8) {
    unsafe {
        let pc = _Unwind_GetIP(c) - 1 - _Unwind_GetRegionStart(c);
        let (mut at, mut step) = (0, 0);
        for _ in 0..var(&mut p) {
            at += var(&mut p);
            let s = var(&mut p);
            if at <= pc {
                step = s;
            }
        }
        let steps = p;
        while step != 0 {
            let mut p = steps.add(step - 1);
            let k = byte(&mut p);
            step = var(&mut p);
            let mut on = k & 4 == 0 || *((_Unwind_GetCFA(c) + var(&mut p)) as *const u8) != 0;
            for _ in 0..k >> 3 {
                let a = spot(&mut p, c, on);
                let k = byte(&mut p);
                let v = sig(&mut p);
                let n = var(&mut p);
                let sh = 64 - (8 << (k & 3));
                if on {
                    let x = match k & 3 {
                        0 => *(a as *const u8) as usize,
                        1 => *(a as *const u16) as usize,
                        2 => *(a as *const u32) as usize,
                        _ => *(a as *const usize),
                    };
                    on = (x.wrapping_sub(v) << sh >> sh < n) == (k & 128 == 0);
                }
            }
            let a = spot(&mut p, c, on);
            if !on {
                continue;
            }
            match k & 3 {
                0 => __unwind_drop(glue(&mut p), a as *mut u8),
                3 => {
                    let to = spot(&mut p, c, true) as *mut u8;
                    let n = var(&mut p);
                    if n == 0 {
                        *to = 2;
                    } else {
                        crate::ptr::copy(a as *const u8, to, n);
                    }
                }
                k => {
                    let left = spot(&mut p, c, true);
                    let z = var(&mut p);
                    let (first, n) = if k == 1 {
                        (1, left)
                    } else {
                        let n = var(&mut p);
                        (0usize.wrapping_sub(n - left), 0)
                    };
                    let f = glue(&mut p);
                    let mut i = first;
                    while i != n {
                        __unwind_drop(f, a.wrapping_add(i.wrapping_mul(z)) as *mut u8);
                        i = i.wrapping_add(1);
                    }
                }
            }
        }
    }
}
/// Called by the unwinder for each frame with rows: first to find who catches (`actions` & 1), then again on the way
/// there. Forced unwinding (8) only drops.
unsafe extern "C" fn __unwind_personality(_version: i32, actions: i32, _class: u64, e: *mut u8, c: *mut u8) -> i32 {
    const FOUND: i32 = 6;
    const LAND: i32 = 7;
    const GO_ON: i32 = 8;
    unsafe {
        let mut rows = _Unwind_GetLanguageSpecificData(c);
        if rows.is_null() {
            return GO_ON;
        }
        if cfg!(target_os = "freebsd") {
            byte(&mut rows);
        }
        let kind = byte(&mut rows);
        if actions & 1 != 0 {
            return if kind == 0 { GO_ON } else { FOUND };
        }
        if kind != 1 {
            run(rows, c);
        }
        if kind == 0 || actions & 8 != 0 {
            return GO_ON;
        }
        if kind != 1 {
            stuck(kind == 2);
        }
        let pad = var(&mut rows);
        _Unwind_SetGR(c, 0, e as usize);
        _Unwind_SetIP(c, _Unwind_GetRegionStart(c) + pad);
        LAND
    }
}
