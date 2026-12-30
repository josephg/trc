// The runtime of wasm programs, in the language itself: one more file of every program, in a module without a name (see
// `load`). Extern fns of the program get what is defined here under their name, so what is not C's begins with `__`.
// What wasm lacks:
#[allow(dead_code)]
mod __derust_rt {
    extern "C" {
        fn __trap() -> !;
    }
    fn __umul(a: u64, b: u64) -> u64 {
        let r = a.wrapping_mul(b);
        if (a | b) >> 32 != 0 && a != 0 && r / a != b {
            unsafe {
                __trap();
            }
        }
        r
    }
    fn __smul(a: i64, b: i64) -> i64 {
        let r = a.wrapping_mul(b);
        if (a as i32 as i64 != a || b as i32 as i64 != b)
            && a != 0
            && (a == -1 && b == -9223372036854775808 || a != -1 && r / a != b)
        {
            unsafe {
                __trap();
            }
        }
        r
    }
}
//--- memory as compiler_builtins has it, also without WASI
#[allow(dead_code)]
mod __derust_b {
    extern "C" {
        fn __memory_copy(d: *mut u8, s: *const u8, n: usize);
        fn __memory_fill(d: *mut u8, v: i32, n: usize);
    }
    fn strlen(p: *const u8) -> usize {
        let mut i = 0;
        while unsafe { *p.add(i) } != 0 {
            i += 1;
        }
        i
    }
    fn memcpy(d: *mut u8, s: *const u8, n: usize) -> *mut u8 {
        unsafe {
            __memory_copy(d, s, n);
        }
        d
    }
    fn memmove(d: *mut u8, s: *const u8, n: usize) -> *mut u8 {
        unsafe {
            __memory_copy(d, s, n);
        }
        d
    }
    fn memset(d: *mut u8, v: i32, n: usize) -> *mut u8 {
        unsafe {
            __memory_fill(d, v, n);
        }
        d
    }
    fn memcmp(a: *const u8, b: *const u8, n: usize) -> i32 {
        let mut i = 0;
        while i < n {
            unsafe {
                let (x, y) = (*a.add(i) as i32, *b.add(i) as i32);
                if x != y {
                    return x - y;
                }
            }
            i += 1;
        }
        0
    }
    fn bcmp(a: *const u8, b: *const u8, n: usize) -> i32 {
        memcmp(a, b, n)
    }
}
//--- memory
#[allow(dead_code)]
mod __derust_m {
    extern "C" {
        fn __memory_grow(pages: usize) -> usize;
        fn __memory_size() -> usize;
        fn __heap_base() -> usize;
        fn __memory_copy(d: *mut u8, s: *const u8, n: usize);
        fn __memory_fill(d: *mut u8, v: i32, n: usize);
    }
    fn abs(n: i32) -> i32 {
        if n < 0 {
            0i32.wrapping_sub(n)
        } else {
            n
        }
    }
    fn labs(n: i32) -> i32 {
        abs(n)
    }
    // A struct with two numbers comes back at an address, which goes first.
    fn div(to: *mut i32, a: i32, b: i32) {
        unsafe {
            *to = a / b;
            *to.add(1) = a % b;
        }
    }
    fn ldiv(to: *mut i32, a: i32, b: i32) {
        div(to, a, b)
    }
    fn lldiv(to: *mut i64, a: i64, b: i64) {
        unsafe {
            *to = a / b;
            *to.add(1) = a % b;
        }
    }
    fn llabs(n: i64) -> i64 {
        if n < 0 {
            0i64.wrapping_sub(n)
        } else {
            n
        }
    }
    // The heap: blocks without gaps up to `TOP`, where what was never used begins. In front of a block's bytes: the
    // size of the block before it, if that is free (else these 4 bytes are that one's last), and its own size, a
    // multiple of 16, + 1 if the block before is in use. Free ones are in lists by size and never next to each other or
    // to `TOP`. Lists 1 to 31 have one size each, above there are two lists per power of two.
    struct Block {
        before: usize,
        size: usize,
        next: *mut Block,
        prev: *mut Block,
    }
    static mut TOP: usize = 0;
    static mut LISTS: [*mut Block; 80] = [0 as *mut Block; 80];
    static mut HIGH: usize = 0; // no list above this one has any
    fn __at(a: usize) -> *mut Block {
        a as *mut Block
    }
    fn __list(s: usize) -> usize {
        if s < 512 {
            return s >> 4;
        }
        let mut k = 0;
        let mut x = s >> 9;
        while x > 1 {
            x >>= 1;
            k += 1;
        }
        32 + 2 * k + (s >> (8 + k) & 1)
    }
    fn __link(b: usize, s: usize) {
        unsafe {
            let (i, p) = (__list(s), __at(b));
            (*p).size = s | 1;
            (*p).prev = __at(0);
            (*p).next = LISTS[i];
            if LISTS[i] as usize != 0 {
                (*LISTS[i]).prev = p;
            }
            LISTS[i] = p;
            if i > HIGH {
                HIGH = i;
            }
            let n = __at(b + s);
            (*n).before = s;
            (*n).size &= !1;
        }
    }
    fn __unlink(p: *mut Block) {
        unsafe {
            let (n, q) = ((*p).next, (*p).prev);
            if n as usize != 0 {
                (*n).prev = q;
            }
            if q as usize != 0 {
                (*q).next = n;
                return;
            }
            let i = __list((*p).size & !15);
            LISTS[i] = n;
            while HIGH > 0 && LISTS[HIGH] as usize == 0 {
                HIGH -= 1;
            }
        }
    }
    fn __is_free(b: usize) -> bool {
        unsafe {
            let n = b + ((*__at(b)).size & !15);
            b != TOP && n != TOP && (*__at(n)).size & 1 == 0
        }
    }
    /// Moves `TOP` to `s` bytes after `b`.
    fn __extend(b: usize, s: usize) -> bool {
        unsafe {
            // `b` is 8 more than a multiple of 16, and the last block has 4 bytes behind its end.
            let (need, have) = (((b >> 4) + (s >> 4) + 4096) >> 12, __memory_size());
            if need > 65535 {
                return false;
            }
            if need > have {
                let more = if have < 256 { have } else { 256 };
                if __memory_grow(need - have + more) == 4294967295 && __memory_grow(need - have) == 4294967295 {
                    return false;
                }
            }
            TOP = b + s;
            true
        }
    }
    /// Makes the block `b` in use, of size `have`, one of size `s`.
    fn __trim(b: usize, have: usize, s: usize) {
        unsafe {
            let p = __at(b);
            if have - s >= 16 {
                (*p).size = s | (*p).size & 1;
                (*__at(b + s)).size = have - s | 1;
                free((b + s + 8) as *mut u8);
            } else {
                (*p).size = have | (*p).size & 1;
            }
        }
    }
    fn __size(n: usize) -> usize {
        if n < 12 {
            16
        } else {
            (n + 19) & !15
        }
    }
    fn malloc(n: usize) -> *mut u8 {
        unsafe {
            if n > 0x7fff0000 {
                return 0 as *mut u8;
            }
            let s = __size(n);
            let mut i = __list(s);
            while i <= HIGH {
                let mut p = LISTS[i];
                // One list has several sizes. From the next on, all are large enough.
                let mut tries = 0;
                while p as usize != 0 && tries < 16 {
                    let have = (*p).size & !15;
                    if have >= s {
                        __unlink(p);
                        let b = p as usize;
                        if have - s >= 16 {
                            (*p).size = s | 1;
                            __link(b + s, have - s);
                        } else {
                            (*__at(b + have)).size |= 1;
                        }
                        return (b + 8) as *mut u8;
                    }
                    p = (*p).next;
                    tries += 1;
                }
                i += 1;
            }
            if TOP == 0 {
                TOP = __heap_base() + 8;
            }
            let b = TOP;
            if !__extend(b, s) {
                return 0 as *mut u8;
            }
            (*__at(b)).size = s | 1;
            (b + 8) as *mut u8
        }
    }
    fn free(p: *mut u8) {
        unsafe {
            if p as usize == 0 {
                return;
            }
            let mut b = p as usize - 8;
            let mut s = (*__at(b)).size & !15;
            let n = b + s;
            if (*__at(b)).size & 1 == 0 {
                let k = (*__at(b)).before;
                b -= k;
                s += k;
                __unlink(__at(b));
            }
            if n == TOP {
                TOP = b;
                return;
            }
            if __is_free(n) {
                __unlink(__at(n));
                s += (*__at(n)).size & !15;
            }
            __link(b, s);
        }
    }
    fn posix_memalign(out: *mut *mut u8, align: usize, n: usize) -> i32 {
        unsafe {
            if n > 0x7fff0000 - align {
                return 48;
            }
            let p = malloc(if align <= 16 { n } else { n + align });
            if p as usize == 0 {
                return 48;
            }
            let (b, d) = (p as usize - 8, (align - 1 & !(p as usize - 1)) & !15);
            let have = (*__at(b)).size & !15;
            // What is before the aligned address becomes a block of its own, and is free again.
            if d != 0 {
                (*__at(b + d)).size = have - d | 1;
                (*__at(b)).size = d | (*__at(b)).size & 1;
                free(p);
            }
            if align > 16 {
                __trim(b + d, have - d, __size(n));
            }
            *out = (b + d + 8) as *mut u8;
            0
        }
    }
    fn calloc(n: usize, m: usize) -> *mut u8 {
        if m != 0 && n > 0x7fff0000 / m {
            return 0 as *mut u8;
        }
        let p = malloc(n * m);
        if p as usize != 0 {
            unsafe {
                __memory_fill(p, 0, n * m);
            }
        }
        p
    }
    fn realloc(p: *mut u8, n: usize) -> *mut u8 {
        unsafe {
            if p as usize == 0 {
                return malloc(n);
            }
            if n > 0x7fff0000 {
                return 0 as *mut u8;
            }
            let (b, s) = (p as usize - 8, __size(n));
            let have = (*__at(b)).size & !15;
            let e = b + have;
            if s <= have {
                __trim(b, have, s);
                return p;
            }
            if e == TOP && __extend(b, s) {
                (*__at(b)).size = s | (*__at(b)).size & 1;
                return p;
            }
            if __is_free(e) {
                let all = have + ((*__at(e)).size & !15);
                if all >= s {
                    __unlink(__at(e));
                    (*__at(b + all)).size |= 1;
                    __trim(b, all, s);
                    return p;
                }
            }
            let q = malloc(n);
            if q as usize != 0 {
                __memory_copy(q, p, have - 4);
                free(p);
            }
            q
        }
    }
}
//--- with the real std, also without WASI: panics that the compiler wrote go to its handler
#[allow(dead_code)]
mod __derust_p {
    // `panic::Location`, and what `places::record` puts behind it.
    struct At {
        file: *const u8,
        n: usize,
        line: u32,
        col: u32,
        text: *const u8,
        // the type of the operands << 25 | the length
        how: u32,
    }
    extern "C" {

        // `how`: 1: the text stays; 2: nobody can catch it

        fn __derust_said(at: *const At, p: *const u8, n: usize, how: i32) -> !;
    }
    // What is longer is cut off.
    static mut SAY: [u8; 4096] = [0; 4096];
    static mut SAID: usize = 0;
    fn __say(p: *const u8, n: usize) {
        unsafe {
            let mut i = 0;
            while i < n && SAID < 4096 {
                SAY[SAID] = *p.add(i);
                SAID += 1;
                i += 1;
            }
        }
    }
    fn __number(v: u64) {
        let mut b = [0u8; 20];
        let mut i = 20;
        let mut v = v;
        loop {
            i -= 1;
            b[i] = 48 + (v % 10) as u8;
            v /= 10;
            if v == 0 {
                break;
            }
        }
        __say(&b[i], 20 - i);
    }
    // For `intrinsics::locate`: `at` is the place of the caller of the fn that calls it, or null.
    fn __locate(out: *mut *const At, at: *const At) {
        if at as usize != 0 {
            unsafe {
                *out = at;
            }
        }
    }
    fn __report(what: *const At, at: *const At, x: i64, y: i64) -> ! {
        unsafe {
            let mut what = what;
            // Overflow in a routine.
            if x == 1 && (*what).how >> 25 == 0 {
                what = what.add(1);
            }
            let (p, n, t) = ((*what).text, (*what).how as usize & 0x1ffffff, (*what).how >> 25);
            if t == 0 {
                __derust_said(at, p, n, 1);
            }
            SAID = 0;
            let (mut x, mut y) = (x, y);
            // See `places::pn::ALIGN`. From 64 on nobody can catch it.
            if t == 65 {
                if x & 0xffffffff == 0xffffffff {
                    let s = if y & 1 == 0 {
                        "null pointer dereference occurred"
                    } else {
                        "null reference produced"
                    };
                    __derust_said(at, s as *const str as *const u8, *(&s as *const &str as *const usize).add(1), 3);
                }
                let mut a = 1i64;
                x += 1;
                y |= 1;
                while y >> 31 == 0 {
                    y = y << 1 | 1;
                    x = (x << 1 | x >> 31) & 0xffffffff;
                    a <<= 1;
                }
                y = a;
            }
            let mut i = 0;
            while i < n {
                let c = *p.add(i);
                if c < 3 {
                    let v = if c == 1 { x } else { y };
                    if t >= 64 {
                        __hex(v as u64);
                    } else if t == 2 {
                        let s = if v & 1 != 0 { "true" } else { "false" };
                        __say(s as *const str as *const u8, 5 - (v & 1) as usize);
                    } else if t < 10 && v < 0 {
                        let m = 45u8;
                        __say(&m, 1);
                        __number(0u64.wrapping_sub(v as u64));
                    } else {
                        __number(v as u64);
                    }
                } else {
                    __say(p.add(i), 1);
                }
                i += 1;
            }
            __derust_said(at, &SAY[0], SAID, if t >= 64 { 2 } else { 0 })
        }
    }
    fn __hex(v: u64) {
        if v > 15 {
            __hex(v >> 4);
        }
        let c = (v & 15) as u8;
        let c = if c < 10 { c | 48 } else { c + 87 };
        __say(&c, 1);
    }
    fn __fail(what: *const At) -> ! {
        __report(what, what, 0, 0)
    }
    fn __bounds(what: *const At, x: usize, y: usize) -> ! {
        __report(what, what, x as i64, y as i64)
    }
    fn __panic() -> ! {
        unsafe { __derust_said(0 as *const At, 0 as *const u8, 0, 0) }
    }
}
