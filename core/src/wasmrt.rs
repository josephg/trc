// The runtime of wasm programs, in the language itself: one more file of every program, in a module without a name (see `load`). Extern fns of the program get what is
// defined here under their name, so what is not C's begins with `__`.
// What wasm lacks:
#[allow(dead_code)]
mod __derust_rt {
    extern "C" { fn __trap() -> !; }
    fn __umul(a: u64, b: u64) -> u64 { let r = a.wrapping_mul(b); if (a | b) >> 32 != 0 && a != 0 && r / a != b { unsafe { __trap(); } } r }
    fn __smul(a: i64, b: i64) -> i64 { let r = a.wrapping_mul(b); if (a as i32 as i64 != a || b as i32 as i64 != b) && a != 0 && (a == -1 && b == -9223372036854775808 || a != -1 && r / a != b) { unsafe { __trap(); } } r }
}
//--- with WASI: a small libc
#[allow(dead_code)]
mod __derust_c {
    struct Iov { p: *const u8, n: usize }
    extern "C" { fn fd_write(fd: i32, v: *const Iov, n: i32, out: *mut usize) -> i32; fn proc_exit(c: i32) -> !; fn __memory_grow(pages: usize) -> usize; fn __memory_size() -> usize; fn __heap_base() -> usize; fn __memory_copy(d: *mut u8, s: *const u8, n: usize); fn __memory_fill(d: *mut u8, v: i32, n: usize); }
    static mut BUF: [u8; 4096] = [0; 4096];
    static mut LEN: usize = 0;
    fn __out(fd: i32, p: *const u8, n: usize) -> isize { unsafe { let mut at = 0; while at < n { let v = Iov { p: p.add(at), n: n - at }; let mut w = 0; if fd_write(fd, &v, 1, &mut w) != 0 { return -1; } at += w; } n as isize } }
    fn __flush() { unsafe { let n = LEN; LEN = 0; __out(1, &BUF[0], n); } }
    fn putchar(c: i32) -> i32 { unsafe { if LEN == 4096 { __flush(); } BUF[LEN] = c as u8; LEN += 1; c & 255 } }
    fn puts(p: *const u8) -> i32 { unsafe { let mut i = 0; while *p.add(i) != 0 { putchar(*p.add(i) as i32); i += 1; } putchar(10) } }
    fn write(fd: i32, p: *const u8, n: usize) -> isize { if fd == 1 { __flush(); } __out(fd, p, n) }
    fn __nothing(p: *mut u8) {}
    static mut AT_EXIT: fn(*mut u8) = __nothing; // one is enough: that of `core::stdio`
    fn __cxa_atexit(f: fn(*mut u8), p: *mut u8, d: *mut u8) -> i32 { unsafe { AT_EXIT = f; } 0 }
    fn __end() { unsafe { AT_EXIT(0 as *mut u8); } __flush(); }
    fn exit(c: i32) -> ! { __end(); unsafe { proc_exit(c) } }
    fn __panic() -> ! { __flush(); unsafe { proc_exit(101) } }
    fn abs(n: i32) -> i32 { if n < 0 { 0i32.wrapping_sub(n) } else { n } }
    fn labs(n: i32) -> i32 { abs(n) }
    fn llabs(n: i64) -> i64 { if n < 0 { 0i64.wrapping_sub(n) } else { n } }
    fn strlen(p: *const u8) -> usize { let mut i = 0; while unsafe { *p.add(i) } != 0 { i += 1; } i }
    fn memcpy(d: *mut u8, s: *const u8, n: usize) -> *mut u8 { unsafe { __memory_copy(d, s, n); } d }
    fn memmove(d: *mut u8, s: *const u8, n: usize) -> *mut u8 { unsafe { __memory_copy(d, s, n); } d }
    fn memset(d: *mut u8, v: i32, n: usize) -> *mut u8 { unsafe { __memory_fill(d, v, n); } d }
    fn memcmp(a: *const u8, b: *const u8, n: usize) -> i32 { let mut i = 0; while i < n { unsafe { let (x, y) = (*a.add(i) as i32, *b.add(i) as i32); if x != y { return x - y; } } i += 1; } 0 }
    // The heap: blocks without gaps up to `TOP`, where what was never used begins. In front of a block's bytes: the size of the block before it, if that
    // is free (else these 4 bytes are that one's last), and its own size, a multiple of 16, + 1 if the block before is in use. Free ones are in lists by
    // size and never next to each other or to `TOP`. Lists 1 to 31 have one size each, above there are two lists per power of two.
    struct Block { before: usize, size: usize, next: *mut Block, prev: *mut Block }
    static mut TOP: usize = 0;
    static mut LISTS: [*mut Block; 80] = [0 as *mut Block; 80];
    static mut HIGH: usize = 0; // no list above this one has any
    fn __at(a: usize) -> *mut Block { a as *mut Block }
    fn __list(s: usize) -> usize { if s < 512 { return s >> 4; } let mut k = 0; let mut x = s >> 9; while x > 1 { x >>= 1; k += 1; } 32 + 2 * k + (s >> (8 + k) & 1) }
    fn __link(b: usize, s: usize) { unsafe {
        let (i, p) = (__list(s), __at(b));
        (*p).size = s | 1; (*p).prev = __at(0); (*p).next = LISTS[i];
        if LISTS[i] as usize != 0 { (*LISTS[i]).prev = p; }
        LISTS[i] = p;
        if i > HIGH { HIGH = i; }
        let n = __at(b + s); (*n).before = s; (*n).size &= !1;
    } }
    fn __unlink(p: *mut Block) { unsafe {
        let (n, q) = ((*p).next, (*p).prev);
        if n as usize != 0 { (*n).prev = q; }
        if q as usize != 0 { (*q).next = n; return; }
        let i = __list((*p).size & !15);
        LISTS[i] = n;
        while HIGH > 0 && LISTS[HIGH] as usize == 0 { HIGH -= 1; }
    } }
    fn __is_free(b: usize) -> bool { unsafe { let n = b + ((*__at(b)).size & !15); b != TOP && n != TOP && (*__at(n)).size & 1 == 0 } }
    /// Moves `TOP` to `s` bytes after `b`.
    fn __extend(b: usize, s: usize) -> bool { unsafe {
        let (need, have) = (((b >> 4) + (s >> 4) + 4095) >> 12, __memory_size());
        if need > 65535 { return false; }
        if need > have { let more = if have < 256 { have } else { 256 }; if __memory_grow(need - have + more) == 4294967295 && __memory_grow(need - have) == 4294967295 { return false; } }
        TOP = b + s;
        true
    } }
    /// Makes the block `b` in use, of size `have`, one of size `s`.
    fn __trim(b: usize, have: usize, s: usize) { unsafe { let p = __at(b); if have - s >= 16 { (*p).size = s | (*p).size & 1; (*__at(b + s)).size = have - s | 1; free((b + s + 8) as *mut u8); } else { (*p).size = have | (*p).size & 1; } } }
    fn __size(n: usize) -> usize { if n < 12 { 16 } else { (n + 19) & !15 } }
    fn malloc(n: usize) -> *mut u8 { unsafe {
        if n > 0x7fff0000 { return 0 as *mut u8; }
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
                    if have - s >= 16 { (*p).size = s | 1; __link(b + s, have - s); } else { (*__at(b + have)).size |= 1; }
                    return (b + 8) as *mut u8;
                }
                p = (*p).next; tries += 1;
            }
            i += 1;
        }
        if TOP == 0 { TOP = __heap_base() + 8; }
        let b = TOP;
        if !__extend(b, s) { return 0 as *mut u8; }
        (*__at(b)).size = s | 1;
        (b + 8) as *mut u8
    } }
    fn free(p: *mut u8) { unsafe {
        if p as usize == 0 { return; }
        let mut b = p as usize - 8;
        let mut s = (*__at(b)).size & !15;
        let n = b + s;
        if (*__at(b)).size & 1 == 0 { let k = (*__at(b)).before; b -= k; s += k; __unlink(__at(b)); }
        if n == TOP { TOP = b; return; }
        if __is_free(n) { __unlink(__at(n)); s += (*__at(n)).size & !15; }
        __link(b, s);
    } }
    fn posix_memalign(out: *mut *mut u8, align: usize, n: usize) -> i32 { unsafe {
        if n > 0x7fff0000 - align { return 48; }
        let p = malloc(if align <= 16 { n } else { n + align });
        if p as usize == 0 { return 48; }
        let (b, d) = (p as usize - 8, (align - 1 & !(p as usize - 1)) & !15);
        let have = (*__at(b)).size & !15;
        // What is before the aligned address becomes a block of its own, and is free again.
        if d != 0 { (*__at(b + d)).size = have - d | 1; (*__at(b)).size = d | (*__at(b)).size & 1; free(p); }
        if align > 16 { __trim(b + d, have - d, __size(n)); }
        *out = (b + d + 8) as *mut u8;
        0
    } }
    fn calloc(n: usize, m: usize) -> *mut u8 { if m != 0 && n > 0x7fff0000 / m { return 0 as *mut u8; } let p = malloc(n * m); if p as usize != 0 { unsafe { __memory_fill(p, 0, n * m); } } p }
    fn realloc(p: *mut u8, n: usize) -> *mut u8 { unsafe {
        if p as usize == 0 { return malloc(n); }
        if n > 0x7fff0000 { return 0 as *mut u8; }
        let (b, s) = (p as usize - 8, __size(n));
        let have = (*__at(b)).size & !15;
        let e = b + have;
        if s <= have { __trim(b, have, s); return p; }
        if e == TOP && __extend(b, s) { (*__at(b)).size = s | (*__at(b)).size & 1; return p; }
        if __is_free(e) {
            let all = have + ((*__at(e)).size & !15);
            if all >= s { __unlink(__at(e)); (*__at(b + all)).size |= 1; __trim(b, all, s); return p; }
        }
        let q = malloc(n);
        if q as usize != 0 { __memory_copy(q, p, have - 4); free(p); }
        q
    } }
}
