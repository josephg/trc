// The runtime of wasm programs, in the language itself: appended to the program's text (see `wasmlink`).
// What wasm lacks:
#[allow(dead_code)]
mod __derust_rt {
    extern "C" { fn __trap() -> !; }
    fn umul(a: u64, b: u64) -> u64 { let r = a.wrapping_mul(b); if (a | b) >> 32 != 0 && a != 0 && r / a != b { unsafe { __trap(); } } r }
    fn smul(a: i64, b: i64) -> i64 { let r = a.wrapping_mul(b); if (a as i32 as i64 != a || b as i32 as i64 != b) && a != 0 && (a == -1 && b == -9223372036854775808 || a != -1 && r / a != b) { unsafe { __trap(); } } r }
}
//--- with WASI: a small libc
#[allow(dead_code)]
mod __derust_c {
    struct Iov { p: *const u8, n: usize }
    struct Free { next: *mut Free }
    extern "C" { fn fd_write(fd: i32, v: *const Iov, n: i32, out: *mut usize) -> i32; fn proc_exit(c: i32) -> !; fn __memory_grow(pages: usize) -> usize; fn __memory_size() -> usize; fn __heap_base() -> usize; }
    static mut BUF: [u8; 4096] = [0; 4096];
    static mut LEN: usize = 0;
    static mut TOP: usize = 0;
    static mut LISTS: [*mut Free; 32] = [0 as *mut Free; 32];
    fn out(fd: i32, p: *const u8, n: usize) -> isize { unsafe { let mut at = 0; while at < n { let v = Iov { p: p.add(at), n: n - at }; let mut w = 0; if fd_write(fd, &v, 1, &mut w) != 0 { return -1; } at += w; } n as isize } }
    fn flush() { unsafe { let n = LEN; LEN = 0; out(1, &BUF[0], n); } }
    fn putchar(c: i32) -> i32 { unsafe { if LEN == 4096 { flush(); } BUF[LEN] = c as u8; LEN += 1; c & 255 } }
    fn puts(p: *const u8) -> i32 { unsafe { let mut i = 0; while *p.add(i) != 0 { putchar(*p.add(i) as i32); i += 1; } putchar(10) } }
    fn write(fd: i32, p: *const u8, n: usize) -> isize { if fd == 1 { flush(); } out(fd, p, n) }
    fn exit(c: i32) -> ! { flush(); unsafe { proc_exit(c) } }
    fn panic() -> ! { exit(101) }
    fn abs(n: i32) -> i32 { if n < 0 { 0i32.wrapping_sub(n) } else { n } }
    fn labs(n: i32) -> i32 { abs(n) }
    fn llabs(n: i64) -> i64 { if n < 0 { 0i64.wrapping_sub(n) } else { n } }
    fn strlen(p: *const u8) -> usize { let mut i = 0; while unsafe { *p.add(i) } != 0 { i += 1; } i }
    // Blocks have a power of two as their size, which is in front of them.
    fn malloc(n: usize) -> *mut u8 { unsafe {
        if n > 0x7fff0000 { return 0 as *mut u8; }
        let mut c = 5; while (1usize << c) < n + 16 { c += 1; }
        let p = LISTS[c];
        if p as usize != 0 { LISTS[c] = (*p).next; return p as *mut u8; }
        if TOP == 0 { TOP = __heap_base(); }
        let (a, e) = (TOP, TOP + (1usize << c));
        let have = __memory_size();
        let need = (e + 65535) / 65536;
        if need > have { let more = if have < 256 { have } else { 256 }; if __memory_grow(need - have + more) == 4294967295 && __memory_grow(need - have) == 4294967295 { return 0 as *mut u8; } }
        TOP = e;
        *(a as *mut usize) = c;
        (a + 16) as *mut u8
    } }
    fn free(p: *mut u8) { unsafe { if p as usize != 0 { let c = *((p as usize - 16) as *mut usize); let p = p as *mut Free; (*p).next = LISTS[c]; LISTS[c] = p; } } }
    fn calloc(n: usize, m: usize) -> *mut u8 { let k = n * m; let p = malloc(k); if p as usize != 0 { let mut i = 0; while i < k { unsafe { *p.add(i) = 0; } i += 1; } } p }
    fn realloc(p: *mut u8, n: usize) -> *mut u8 { unsafe {
        if p as usize == 0 { return malloc(n); }
        let old = (1usize << *((p as usize - 16) as *mut usize)) - 16;
        if n <= old { return p; }
        let q = malloc(n);
        if q as usize != 0 { let mut i = 0; while i < old { *q.add(i) = *p.add(i); i += 1; } free(p); }
        q
    } }
}
