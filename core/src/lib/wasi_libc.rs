// --- what the real std calls of wasi-libc on wasm32-wasip1, over the imports of WASI Part of the runtime of a program
// (see wasmrt.rs, which has the heap), if it stands on the real std. No text of wasi-libc is copied, but the behaviour
// is its:
// - names, numbers and layouts: the crate libc of rust-src, src/wasi/mod.rs (MIT or Apache-2.0); of the imports: the
//   crate wasip1 (Apache-2.0 WITH LLVM-exception, Apache-2.0 or MIT)
// - `lookup`, `absolute`, `chdir`: how a path finds a directory that was given to the program, as
//   libc-bottom-half/sources/{preopens,chdir}.c of wasi-libc do it
// - `openat`: which rights are asked for, as libc-bottom-half/cloudlibc/src/libc/fcntl/openat.c (BSD-2-Clause);
//   `isatty` as sources/isatty.c
// - the texts of errors: src/errno/__strerror.h of musl (MIT, Copyright (c) 2005-2020 Rich Felker, et al.)
#[allow(dead_code, non_upper_case_globals)]
mod __derust_c {
    #[repr(C)]
    struct Iov {
        p: *const u8,
        n: usize,
    }
    #[repr(C)]
    struct Time {
        sec: i64,
        nsec: i32,
    }
    #[repr(C)]
    struct FdStat {
        kind: u8,
        flags: u16,
        rights: u64,
        inherit: u64,
    }
    #[repr(C)]
    struct FileStat {
        dev: u64,
        ino: u64,
        kind: u8,
        links: u64,
        size: u64,
        atim: u64,
        mtim: u64,
        ctim: u64,
    }
    #[repr(C)]
    struct Stat {
        dev: u64,
        ino: u64,
        links: u64,
        mode: u32,
        uid: u32,
        gid: u32,
        pad: u32,
        rdev: u64,
        size: u64,
        blksize: i32,
        blocks: i64,
        atim: Time,
        mtim: Time,
        ctim: Time,
        more: [u64; 3],
    }
    #[repr(C)]
    struct Entry {
        next: u64,
        ino: u64,
        n: u32,
        kind: u8,
    }
    struct Given {
        fd: i32,
        name: *mut u8,
        n: usize,
        next: *mut Given,
    }
    struct Dir {
        fd: i32,
        cookie: u64,
        at: usize,
        n: usize,
        last: bool,
        buf: [u64; 512],
        out: [u64; 40],
    }
    extern "C" {
        fn __stop() -> !;
        fn malloc(n: usize) -> *mut u8;
        fn free(p: *mut u8);
        fn strlen(p: *const u8) -> usize;
        fn memcpy(d: *mut u8, s: *const u8, n: usize) -> *mut u8;
        fn memcmp(a: *const u8, b: *const u8, n: usize) -> i32;
        fn memmove(d: *mut u8, s: *const u8, n: usize) -> *mut u8;
        fn proc_exit(c: i32) -> !;
        fn environ_sizes_get(n: *mut usize, len: *mut usize) -> i32;
        fn environ_get(e: *mut *mut u8, buf: *mut u8) -> i32;
        fn clock_time_get(id: i32, precision: i64, out: *mut u64) -> i32;
        fn clock_res_get(id: i32, out: *mut u64) -> i32;
        fn poll_oneoff(i: *const u64, o: *mut u64, n: i32, out: *mut usize) -> i32;
        fn fd_close(fd: i32) -> i32;
        fn fd_sync(fd: i32) -> i32;
        fn fd_datasync(fd: i32) -> i32;
        fn fd_renumber(fd: i32, to: i32) -> i32;
        fn fd_seek(fd: i32, at: i64, whence: i32, out: *mut i64) -> i32;
        fn fd_read(fd: i32, v: *const Iov, n: i32, out: *mut usize) -> i32;
        fn fd_write(fd: i32, v: *const Iov, n: i32, out: *mut usize) -> i32;
        fn fd_pread(fd: i32, v: *const Iov, n: i32, at: i64, out: *mut usize) -> i32;
        fn fd_pwrite(fd: i32, v: *const Iov, n: i32, at: i64, out: *mut usize) -> i32;
        fn fd_fdstat_get(fd: i32, out: *mut FdStat) -> i32;
        fn fd_fdstat_set_flags(fd: i32, flags: i32) -> i32;
        fn fd_filestat_get(fd: i32, out: *mut FileStat) -> i32;
        fn fd_filestat_set_size(fd: i32, n: i64) -> i32;
        fn fd_filestat_set_times(fd: i32, a: i64, m: i64, flags: i32) -> i32;
        fn fd_prestat_get(fd: i32, out: *mut u32) -> i32;
        fn fd_prestat_dir_name(fd: i32, p: *mut u8, n: usize) -> i32;
        fn fd_readdir(fd: i32, p: *mut u8, n: usize, cookie: i64, out: *mut usize) -> i32;
        fn path_open(
            fd: i32,
            look: i32,
            p: *const u8,
            n: usize,
            how: i32,
            rights: i64,
            inherit: i64,
            flags: i32,
            out: *mut i32,
        ) -> i32;
        fn path_create_directory(fd: i32, p: *const u8, n: usize) -> i32;
        fn path_remove_directory(fd: i32, p: *const u8, n: usize) -> i32;
        fn path_unlink_file(fd: i32, p: *const u8, n: usize) -> i32;
        fn path_filestat_get(fd: i32, look: i32, p: *const u8, n: usize, out: *mut FileStat) -> i32;
        fn path_filestat_set_times(fd: i32, look: i32, p: *const u8, n: usize, a: i64, m: i64, flags: i32) -> i32;
        fn path_link(fd: i32, look: i32, p: *const u8, n: usize, to: i32, q: *const u8, m: usize) -> i32;
        fn path_rename(fd: i32, p: *const u8, n: usize, to: i32, q: *const u8, m: usize) -> i32;
        fn path_symlink(p: *const u8, n: usize, fd: i32, q: *const u8, m: usize) -> i32;
        fn path_readlink(fd: i32, p: *const u8, n: usize, buf: *mut u8, len: usize, out: *mut usize) -> i32;
    }
    #[unsafe(no_mangle)]
    static mut errno: i32 = 0;
    #[unsafe(no_mangle)]
    static _CLOCK_REALTIME: u8 = 0;
    #[unsafe(no_mangle)]
    static _CLOCK_MONOTONIC: u8 = 1;
    fn __errno_location() -> *mut i32 {
        unsafe { &mut errno }
    }
    /// The numbers of WASI's errors are those of this libc.
    fn __set(e: i32) -> i32 {
        unsafe {
            errno = e;
        }
        -1
    }
    fn __ret(e: i32) -> i32 {
        if e != 0 {
            __set(e)
        } else {
            0
        }
    }
    fn __null() -> *mut u8 {
        0 as *mut u8
    }
    fn __copy(p: *const u8, n: usize) -> *mut u8 {
        unsafe {
            let q = malloc(n + 1);
            if q as usize != 0 {
                memcpy(q, p, n);
                *q.add(n) = 0;
            } else {
                errno = 48;
            }
            q
        }
    }

    // What C's own output holds back, for programs that call it.
    static mut OUT: [u8; 1024] = [0; 1024];
    static mut HELD: usize = 0;
    // In every module: with a check for the index all that panics need would be in each, too.
    fn __end() {
        unsafe {
            let n = HELD;
            HELD = 0;
            let mut at = 0;
            while at < n {
                let k = write(1, (&OUT as *const [u8; 1024] as *const u8).add(at), n - at);
                if k <= 0 {
                    return;
                }
                at += k as usize;
            }
        }
    }
    fn putchar(c: i32) -> i32 {
        unsafe {
            if HELD == 1024 {
                __end();
            }
            OUT[HELD] = c as u8;
            HELD += 1;
            c & 255
        }
    }
    fn puts(p: *const u8) -> i32 {
        unsafe {
            let mut i = 0;
            while *p.add(i) != 0 {
                putchar(*p.add(i) as i32);
                i += 1;
            }
            putchar(10)
        }
    }
    fn exit(c: i32) -> ! {
        __end();
        unsafe { proc_exit(c) }
    }
    fn _exit(c: i32) -> ! {
        unsafe { proc_exit(c) }
    }
    fn abort() -> ! {
        __end();
        unsafe { __stop() }
    }
    fn sched_yield() -> i32 {
        0
    }

    // There is one thread, and it does not end before the program does: no destructor of a key ever runs.
    static mut KEYS: [usize; 128] = [0; 128];
    static mut USED: [bool; 128] = [false; 128];
    // 58: ENOTSUP, which std then reports.
    fn pthread_create(t: usize, a: usize, f: usize, x: usize) -> i32 {
        58
    }
    fn pthread_detach(t: usize) -> i32 {
        0
    }
    fn pthread_join(t: usize, r: usize) -> i32 {
        28
    }
    fn pthread_attr_init(a: usize) -> i32 {
        0
    }
    fn pthread_attr_setstacksize(a: usize, n: usize) -> i32 {
        0
    }
    fn pthread_attr_destroy(a: usize) -> i32 {
        0
    }
    fn pthread_key_create(k: *mut u32, f: usize) -> i32 {
        unsafe {
            let mut i = 0;
            while i < 128 {
                if !USED[i] {
                    USED[i] = true;
                    KEYS[i] = 0;
                    *k = i as u32;
                    return 0;
                }
                i += 1;
            }
            6
        }
    }
    fn pthread_key_delete(k: u32) -> i32 {
        unsafe {
            if k > 127 || !USED[k as usize] {
                return 28;
            }
            USED[k as usize] = false;
            0
        }
    }
    fn pthread_getspecific(k: u32) -> usize {
        unsafe {
            if k > 127 {
                0
            } else {
                KEYS[k as usize]
            }
        }
    }
    fn pthread_setspecific(k: u32, v: usize) -> i32 {
        unsafe {
            if k > 127 || !USED[k as usize] {
                return 28;
            }
            KEYS[k as usize] = v;
            0
        }
    }

    // The environment.
    static mut ENV: *mut *mut u8 = 0 as *mut *mut u8;
    static mut ENVS: usize = 0;
    static mut ENV_ROOM: usize = 0;
    static NONE: [usize; 1] = [0];
    fn __environ() -> *mut *mut u8 {
        unsafe {
            if ENV as usize != 0 {
                return ENV;
            }
            let (mut n, mut len) = (0, 0);
            if environ_sizes_get(&mut n, &mut len) != 0 {
                __stop();
            }
            let (l, b) = (malloc((n + 1) * 4) as *mut *mut u8, malloc(len + 1));
            if l as usize == 0 || b as usize == 0 || environ_get(l, b) != 0 {
                __stop();
            }
            *l.add(n) = __null();
            ENV = l;
            ENVS = n;
            ENV_ROOM = n + 1;
            l
        }
    }
    fn __wasilibc_get_environ() -> *mut *mut u8 {
        __environ()
    }
    /// Where `name`, of `n` bytes, stands.
    fn __env(name: *const u8, n: usize) -> usize {
        unsafe {
            let l = __environ();
            let mut i = 0;
            while i < ENVS {
                let p = *l.add(i);
                let k = strlen(p);
                if k > n && *p.add(n) == 61 && memcmp(p, name, n) == 0 {
                    return i;
                }
                i += 1;
            }
            i
        }
    }
    fn __name(p: *const u8) -> usize {
        unsafe {
            let n = strlen(p);
            let mut i = 0;
            while i < n {
                if *p.add(i) == 61 {
                    return 0;
                }
                i += 1;
            }
            n
        }
    }
    fn getenv(name: *const u8) -> *mut u8 {
        unsafe {
            let n = __name(name);
            let i = __env(name, n);
            if n == 0 || i == ENVS {
                __null()
            } else {
                (*ENV.add(i)).add(n + 1)
            }
        }
    }
    fn setenv(name: *const u8, v: *const u8, over: i32) -> i32 {
        unsafe {
            let (n, m) = (__name(name), strlen(v));
            if n == 0 {
                return __set(28);
            }
            let i = __env(name, n);
            if i < ENVS && over == 0 {
                return 0;
            }
            let s = malloc(n + m + 2);
            if s as usize == 0 {
                return __set(48);
            }
            memcpy(s, name, n);
            *s.add(n) = 61;
            memcpy(s.add(n + 1), v, m + 1);
            // What was there may still be in someone's hands: `getenv` gives it away.
            if i < ENVS {
                *ENV.add(i) = s;
                return 0;
            }
            if ENVS + 2 > ENV_ROOM {
                let l = malloc((ENV_ROOM + 1) * 8) as *mut *mut u8;
                if l as usize == 0 {
                    return __set(48);
                }
                memcpy(l as *mut u8, ENV as *const u8, ENVS * 4);
                ENV = l;
                ENV_ROOM = (ENV_ROOM + 1) * 2;
            }
            *ENV.add(ENVS) = s;
            ENVS += 1;
            *ENV.add(ENVS) = __null();
            0
        }
    }
    fn unsetenv(name: *const u8) -> i32 {
        unsafe {
            let n = __name(name);
            if n == 0 {
                return __set(28);
            }
            loop {
                let i = __env(name, n);
                if i == ENVS {
                    return 0;
                }
                memmove(ENV.add(i) as *mut u8, ENV.add(i + 1) as *const u8, (ENVS - i) * 4);
                ENVS -= 1;
            }
        }
    }

    // Time.
    fn __time(t: u64) -> Time {
        Time { sec: (t / 1000000000) as i64, nsec: (t % 1000000000) as i32 }
    }
    fn clock_gettime(id: *const u8, out: *mut Time) -> i32 {
        unsafe {
            let mut t = 0;
            let e = clock_time_get(*id as i32, 1, &mut t);
            if e != 0 {
                return __set(e);
            }
            *out = __time(t);
            0
        }
    }
    fn clock_getres(id: *const u8, out: *mut Time) -> i32 {
        unsafe {
            let mut t = 0;
            let e = clock_res_get(*id as i32, &mut t);
            if e != 0 {
                return __set(e);
            }
            if out as usize != 0 {
                *out = __time(t);
            }
            0
        }
    }
    fn __sleep(clock: u8, flags: i32, t: *const Time) -> i32 {
        unsafe {
            if (flags & !1) != 0 || (*t).nsec < 0 || (*t).nsec > 999999999 {
                return 28;
            }
            if (*t).sec < 0 {
                return if flags == 0 { 28 } else { 0 };
            }
            // Longer than there are numbers for: until the end of them.
            let ns = if (*t).sec > 18446744072 {
                !0
            } else {
                (*t).sec as u64 * 1000000000 + (*t).nsec as u64
            };
            let s = [0u64, 0, clock as u64, ns, 0, flags as u64];
            let mut o = [0u64; 4];
            let mut n = 0;
            let e = poll_oneoff(&s[0], &mut o[0], 1, &mut n);
            if e != 0 {
                e
            } else {
                (o[1] & 65535) as i32
            }
        }
    }
    fn nanosleep(t: *const Time, left: *mut Time) -> i32 {
        let e = __sleep(1, 0, t);
        if e == 0 && left as usize != 0 {
            unsafe {
                *left = Time { sec: 0, nsec: 0 };
            }
        }
        __ret(e)
    }
    fn clock_nanosleep(id: *const u8, flags: i32, t: *const Time, left: *mut Time) -> i32 {
        let e = __sleep(unsafe { *id }, flags, t);
        if e == 0 && left as usize != 0 {
            unsafe {
                *left = Time { sec: 0, nsec: 0 };
            }
        }
        e
    }
    fn usleep(us: u32) -> i32 {
        let t = Time { sec: (us / 1000000) as i64, nsec: (us % 1000000 * 1000) as i32 };
        __ret(__sleep(1, 0, &t))
    }
    fn sysconf(what: i32) -> i32 {
        if what == 30 {
            65536
        } else if what == 83 || what == 84 {
            1
        } else if what == 60 {
            1024
        } else {
            __set(28)
        }
    }

    // Files that are open.
    fn close(fd: i32) -> i32 {
        __ret(unsafe { fd_close(fd) })
    }
    fn fsync(fd: i32) -> i32 {
        __ret(unsafe { fd_sync(fd) })
    }
    fn fdatasync(fd: i32) -> i32 {
        __ret(unsafe { fd_datasync(fd) })
    }
    fn __wasilibc_fd_renumber(fd: i32, to: i32) -> i32 {
        __ret(unsafe { fd_renumber(fd, to) })
    }
    fn __moved(e: i32, n: usize) -> isize {
        if e != 0 {
            __set(e) as isize
        } else {
            n as isize
        }
    }
    fn readv(fd: i32, v: *const Iov, n: i32) -> isize {
        if n < 0 {
            return __set(28) as isize;
        }
        let mut m = 0;
        let e = unsafe { fd_read(fd, v, n, &mut m) };
        __moved(e, m)
    }
    fn writev(fd: i32, v: *const Iov, n: i32) -> isize {
        if n < 0 {
            return __set(28) as isize;
        }
        let mut m = 0;
        let e = unsafe { fd_write(fd, v, n, &mut m) };
        __moved(e, m)
    }
    fn preadv(fd: i32, v: *const Iov, n: i32, at: i64) -> isize {
        if n < 0 || at < 0 {
            return __set(28) as isize;
        }
        let mut m = 0;
        let e = unsafe { fd_pread(fd, v, n, at, &mut m) };
        __moved(e, m)
    }
    fn pwritev(fd: i32, v: *const Iov, n: i32, at: i64) -> isize {
        if n < 0 || at < 0 {
            return __set(28) as isize;
        }
        let mut m = 0;
        let e = unsafe { fd_pwrite(fd, v, n, at, &mut m) };
        __moved(e, m)
    }
    fn read(fd: i32, p: *mut u8, n: usize) -> isize {
        let v = Iov { p: p as *const u8, n: n };
        readv(fd, &v, 1)
    }
    fn write(fd: i32, p: *const u8, n: usize) -> isize {
        let v = Iov { p: p, n: n };
        writev(fd, &v, 1)
    }
    fn pread(fd: i32, p: *mut u8, n: usize, at: i64) -> isize {
        let v = Iov { p: p as *const u8, n: n };
        preadv(fd, &v, 1, at)
    }
    fn pwrite(fd: i32, p: *const u8, n: usize, at: i64) -> isize {
        let v = Iov { p: p, n: n };
        pwritev(fd, &v, 1, at)
    }
    fn lseek(fd: i32, at: i64, whence: i32) -> i64 {
        let mut o = 0;
        let e = unsafe { fd_seek(fd, at, whence, &mut o) };
        if e != 0 {
            __set(e) as i64
        } else {
            o
        }
    }
    fn ftruncate(fd: i32, n: i64) -> i32 {
        if n < 0 {
            return __set(28);
        }
        __ret(unsafe { fd_filestat_set_size(fd, n) })
    }
    fn __fdstat(fd: i32, o: *mut FdStat) -> i32 {
        unsafe { fd_fdstat_get(fd, o) }
    }
    fn isatty(fd: i32) -> i32 {
        let mut s = FdStat { kind: 0, flags: 0, rights: 0, inherit: 0 };
        let e = __fdstat(fd, &mut s);
        if e != 0 {
            __set(e);
            return 0;
        }
        // A device of characters on which one cannot seek or tell.
        if s.kind != 2 || s.rights & 0x24 != 0 {
            __set(59);
            return 0;
        }
        1
    }
    fn fcntl(fd: i32, what: i32, more: *const i32) -> i32 {
        unsafe {
            if what == 1 {
                return 1;
            }
            if what == 2 {
                return 0;
            }
            if what == 4 {
                return __ret(fd_fdstat_set_flags(fd, *more & 0xfff));
            }
            if what != 3 {
                return __set(28);
            }
            let mut s = FdStat { kind: 0, flags: 0, rights: 0, inherit: 0 };
            let e = __fdstat(fd, &mut s);
            if e != 0 {
                return __set(e);
            }
            let (r, w) = (s.rights & 0x4002 != 0, s.rights & 0x40 != 0);
            s.flags as i32
                | if r { 0x04000000 } else { 0 }
                | if w { 0x10000000 } else { 0 }
                | if !r && !w { 0x08000000 } else { 0 }
        }
    }
    /// `FIONBIO` only.
    fn ioctl(fd: i32, what: i32, more: *const *const i32) -> i32 {
        unsafe {
            if what != 2 {
                return __set(28);
            }
            let mut s = FdStat { kind: 0, flags: 0, rights: 0, inherit: 0 };
            let e = __fdstat(fd, &mut s);
            if e != 0 {
                return __set(e);
            }
            __ret(fd_fdstat_set_flags(
                fd,
                if **more != 0 {
                    s.flags as i32 | 4
                } else {
                    s.flags as i32 & !4
                },
            ))
        }
    }

    // Paths. A program has no root, only the directories that it was given, each with a name.
    static mut GIVEN: *mut Given = 0 as *mut Given;
    static mut ASKED: bool = false;
    static mut CWD: *mut u8 = 0 as *mut u8;
    static ROOT: [u8; 2] = [47, 0];
    static DOT: [u8; 2] = [46, 0];
    /// Without `/`, `./` and a last `.` in front.
    fn __strip(p: *const u8) -> *const u8 {
        unsafe {
            let mut p = p;
            loop {
                if *p == 47 {
                    p = p.add(1);
                } else if *p == 46 && *p.add(1) == 47 {
                    p = p.add(2);
                } else if *p == 46 && *p.add(1) == 0 {
                    p = p.add(1);
                } else {
                    return p;
                }
            }
        }
    }
    fn __given() -> *mut Given {
        unsafe {
            if ASKED {
                return GIVEN;
            }
            ASKED = true;
            let mut fd = 3;
            loop {
                let mut s = [0u32; 2];
                if fd_prestat_get(fd, &mut s[0]) != 0 {
                    return GIVEN;
                }
                if s[0] & 255 == 0 {
                    let (n, q, x) = (s[1] as usize, malloc(s[1] as usize + 1), malloc(16) as *mut Given);
                    if q as usize == 0 || x as usize == 0 || fd_prestat_dir_name(fd, q, n) != 0 {
                        __stop();
                    }
                    *q.add(n) = 0;
                    let name = __strip(q) as *mut u8;
                    // The last one is the first that is looked at.
                    *x = Given { fd: fd, name: name, n: strlen(name), next: GIVEN };
                    GIVEN = x;
                }
                fd += 1;
            }
        }
    }
    fn __cwd() -> *const u8 {
        unsafe {
            if CWD as usize != 0 {
                CWD as *const u8
            } else {
                &ROOT[0]
            }
        }
    }
    /// `p`, seen from the present directory: starts with `/`. To be freed.
    fn __absolute(p: *const u8) -> *mut u8 {
        unsafe {
            let mut p = p;
            if *p == 47 {
                return __copy(p, strlen(p));
            }
            if *p == 46 && (*p.add(1) == 0 || *p.add(1) == 47 && *p.add(2) == 0) {
                p = p.add(1);
                if *p == 47 {
                    p = p.add(1);
                }
            }
            while *p == 46 && *p.add(1) == 47 {
                p = p.add(2);
            }
            let (d, m) = (__cwd(), strlen(p));
            let n = strlen(d);
            if m == 0 {
                return __copy(d, n);
            }
            let q = malloc(n + m + 2);
            if q as usize == 0 {
                errno = 48;
                return q;
            }
            memcpy(q, d, n);
            let k = if *d.add(n - 1) == 47 {
                n
            } else {
                *q.add(n) = 47;
                n + 1
            };
            memcpy(q.add(k), p, m + 1);
            q
        }
    }
    /// A path as WASI takes it: seen from the directory `fd`. `all` is to be freed.
    struct Place {
        fd: i32,
        p: *const u8,
        n: usize,
        all: *mut u8,
        dir: *const u8,
    }
    /// Errors: `errno` is set and `fd` is -1.
    fn __lookup(at: i32, path: *const u8) -> Place {
        unsafe {
            // `AT_FDCWD`
            if at != -2 && *path != 47 {
                return Place { fd: at, p: path, n: strlen(path), all: __null(), dir: path };
            }
            let mut r = Place { fd: -1, p: path, n: 0, all: __null(), dir: path };
            let all = __absolute(path);
            if all as usize == 0 {
                return r;
            }
            let mut p = all as *const u8;
            while *p == 47 {
                p = p.add(1);
            }
            let (mut x, mut best) = (__given(), 0);
            while x as usize != 0 {
                let n = (*x).n;
                if r.fd == -1 || n > best {
                    let mut i = 0;
                    while i < n && *p.add(i) == *(*x).name.add(i) && *p.add(i) != 0 {
                        i += 1;
                    }
                    if i == n {
                        while i > 0 && *(*x).name.add(i - 1) == 47 {
                            i -= 1;
                        }
                        let last = *p.add(i);
                        if n == 0 || last == 47 || last == 0 {
                            r.fd = (*x).fd;
                            r.dir = (*x).name as *const u8;
                            best = n;
                        }
                    }
                }
                x = (*x).next;
            }
            if r.fd == -1 {
                free(all);
                errno = 44;
                return r;
            }
            r.all = all;
            r.p = p.add(best);
            while *r.p == 47 {
                r.p = r.p.add(1);
            }
            if *r.p == 0 {
                r.p = &DOT[0];
            }
            r.n = strlen(r.p);
            r
        }
    }
    fn __done(x: &Place, e: i32) -> i32 {
        unsafe {
            free(x.all);
        }
        __ret(e)
    }

    fn openat(at: i32, path: *const u8, flags: i32, more: *const i32) -> i32 {
        unsafe {
            let how = flags as u32 >> 25 & 15;
            // O_EXEC 1, O_RDONLY 2, O_SEARCH 4, O_WRONLY 8
            if how != 1 && how != 2 && how != 4 && how != 8 && how != 10 {
                return __set(28);
            }
            // All, but of fd_datasync, fd_read, fd_write, fd_allocate, fd_readdir and fd_filestat_set_size only what
            // this way of opening needs.
            let max = !0x404143 | if how & 2 != 0 { 0x4002 } else { 0u64 } | if how & 8 != 0 { 0x400141 } else { 0 };
            let x = __lookup(at, path);
            if x.fd == -1 {
                return -1;
            }
            let mut s = FdStat { kind: 0, flags: 0, rights: 0, inherit: 0 };
            let e = __fdstat(x.fd, &mut s);
            if e != 0 {
                return __done(&x, e);
            }
            let mut fd = -1;
            let e = path_open(
                x.fd,
                if flags & 0x01000000 != 0 { 0 } else { 1 },
                x.p,
                x.n,
                flags >> 12 & 0xfff,
                (max & s.inherit) as i64,
                s.inherit as i64,
                flags & 0xfff,
                &mut fd,
            );
            if __done(&x, e) != 0 {
                -1
            } else {
                fd
            }
        }
    }
    fn open(path: *const u8, flags: i32, more: *const i32) -> i32 {
        openat(-2, path, flags, more)
    }
    fn __stat(s: &FileStat, o: *mut Stat) {
        unsafe {
            let mode = [0u32, 0o60000, 0o20000, 0o40000, 0o100000, 0o140000, 0o140000, 0o120000];
            *o = Stat {
                dev: s.dev,
                ino: s.ino,
                links: s.links,
                mode: if s.kind < 8 { mode[s.kind as usize] } else { 0 },
                uid: 0,
                gid: 0,
                pad: 0,
                rdev: 0,
                size: s.size,
                blksize: 0,
                blocks: 0,
                atim: __time(s.atim),
                mtim: __time(s.mtim),
                ctim: __time(s.ctim),
                more: [0; 3],
            };
        }
    }
    fn __empty() -> FileStat {
        FileStat { dev: 0, ino: 0, kind: 0, links: 0, size: 0, atim: 0, mtim: 0, ctim: 0 }
    }
    fn fstat(fd: i32, o: *mut Stat) -> i32 {
        let mut s = __empty();
        let e = unsafe { fd_filestat_get(fd, &mut s) };
        if e != 0 {
            return __set(e);
        }
        __stat(&s, o);
        0
    }
    fn fstatat(at: i32, path: *const u8, o: *mut Stat, flags: i32) -> i32 {
        let x = __lookup(at, path);
        if x.fd == -1 {
            return -1;
        }
        let mut s = __empty();
        let e = unsafe { path_filestat_get(x.fd, if flags & 1 != 0 { 0 } else { 1 }, x.p, x.n, &mut s) };
        if __done(&x, e) != 0 {
            return -1;
        }
        __stat(&s, o);
        0
    }
    fn stat(path: *const u8, o: *mut Stat) -> i32 {
        fstatat(-2, path, o, 0)
    }
    fn lstat(path: *const u8, o: *mut Stat) -> i32 {
        fstatat(-2, path, o, 1)
    }
    fn mkdirat(at: i32, path: *const u8, mode: u32) -> i32 {
        let x = __lookup(at, path);
        if x.fd == -1 {
            return -1;
        }
        let e = unsafe { path_create_directory(x.fd, x.p, x.n) };
        __done(&x, e)
    }
    fn mkdir(path: *const u8, mode: u32) -> i32 {
        mkdirat(-2, path, mode)
    }
    fn unlinkat(at: i32, path: *const u8, flags: i32) -> i32 {
        let x = __lookup(at, path);
        if x.fd == -1 {
            return -1;
        }
        let e = unsafe {
            if flags & 4 != 0 {
                path_remove_directory(x.fd, x.p, x.n)
            } else {
                path_unlink_file(x.fd, x.p, x.n)
            }
        };
        __done(&x, e)
    }
    fn unlink(path: *const u8) -> i32 {
        unlinkat(-2, path, 0)
    }
    fn rmdir(path: *const u8) -> i32 {
        unlinkat(-2, path, 4)
    }
    fn renameat(at: i32, path: *const u8, to: i32, new: *const u8) -> i32 {
        let x = __lookup(at, path);
        if x.fd == -1 {
            return -1;
        }
        let y = __lookup(to, new);
        if y.fd == -1 {
            unsafe {
                free(x.all);
            }
            return -1;
        }
        let e = unsafe { path_rename(x.fd, x.p, x.n, y.fd, y.p, y.n) };
        unsafe {
            free(y.all);
        }
        __done(&x, e)
    }
    fn rename(path: *const u8, new: *const u8) -> i32 {
        renameat(-2, path, -2, new)
    }
    fn linkat(at: i32, path: *const u8, to: i32, new: *const u8, flags: i32) -> i32 {
        let x = __lookup(at, path);
        if x.fd == -1 {
            return -1;
        }
        let y = __lookup(to, new);
        if y.fd == -1 {
            unsafe {
                free(x.all);
            }
            return -1;
        }
        let e = unsafe { path_link(x.fd, if flags & 2 != 0 { 1 } else { 0 }, x.p, x.n, y.fd, y.p, y.n) };
        unsafe {
            free(y.all);
        }
        __done(&x, e)
    }
    fn link(path: *const u8, new: *const u8) -> i32 {
        linkat(-2, path, -2, new, 0)
    }
    fn symlinkat(what: *const u8, at: i32, path: *const u8) -> i32 {
        let x = __lookup(at, path);
        if x.fd == -1 {
            return -1;
        }
        let e = unsafe { path_symlink(what, strlen(what), x.fd, x.p, x.n) };
        __done(&x, e)
    }
    fn symlink(what: *const u8, path: *const u8) -> i32 {
        symlinkat(what, -2, path)
    }
    fn readlinkat(at: i32, path: *const u8, p: *mut u8, n: usize) -> isize {
        let x = __lookup(at, path);
        if x.fd == -1 {
            return -1;
        }
        let mut m = 0;
        let e = unsafe { path_readlink(x.fd, x.p, x.n, p, n, &mut m) };
        if __done(&x, e) != 0 {
            -1
        } else {
            m as isize
        }
    }
    fn readlink(path: *const u8, p: *mut u8, n: usize) -> isize {
        readlinkat(-2, path, p, n)
    }
    /// What of `t`, a time to read and one to write, is to be set: numbers in `a` and `m`, and the flags of WASI. -1 if
    /// that cannot be.
    fn __times(t: *const Time, a: &mut u64, m: &mut u64) -> i32 {
        unsafe {
            if t as usize == 0 {
                return 10;
            }
            let (mut r, mut i) = (0, 0);
            while i < 2 {
                let x = t.add(i);
                // UTIME_NOW, UTIME_OMIT
                if (*x).nsec == -1 {
                    r |= 2 << (2 * i);
                } else if (*x).nsec != -2 {
                    if (*x).sec < 0 || (*x).sec > 18446744072 || (*x).nsec < 0 || (*x).nsec > 999999999 {
                        return -1;
                    }
                    let v = (*x).sec as u64 * 1000000000 + (*x).nsec as u64;
                    if i == 0 {
                        *a = v;
                    } else {
                        *m = v;
                    }
                    r |= 1 << (2 * i);
                }
                i += 1;
            }
            r
        }
    }
    fn futimens(fd: i32, t: *const Time) -> i32 {
        let (mut a, mut m) = (0, 0);
        let f = __times(t, &mut a, &mut m);
        if f < 0 {
            return __set(28);
        }
        __ret(unsafe { fd_filestat_set_times(fd, a as i64, m as i64, f) })
    }
    fn utimensat(at: i32, path: *const u8, t: *const Time, flags: i32) -> i32 {
        let (mut a, mut m) = (0, 0);
        let f = __times(t, &mut a, &mut m);
        if f < 0 {
            return __set(28);
        }
        let x = __lookup(at, path);
        if x.fd == -1 {
            return -1;
        }
        let e = unsafe {
            path_filestat_set_times(x.fd, if flags & 1 != 0 { 0 } else { 1 }, x.p, x.n, a as i64, m as i64, f)
        };
        __done(&x, e)
    }
    // WASI knows no permissions.
    fn chmod(path: *const u8, mode: u32) -> i32 {
        __set(58)
    }
    fn fchmod(fd: i32, mode: u32) -> i32 {
        __set(58)
    }

    fn getcwd(p: *mut u8, n: usize) -> *mut u8 {
        unsafe {
            let d = __cwd();
            let k = strlen(d);
            if p as usize == 0 {
                return __copy(d, k);
            }
            if n < k + 1 {
                errno = 68;
                return __null();
            }
            memcpy(p, d, k + 1);
            p
        }
    }
    fn chdir(path: *const u8) -> i32 {
        unsafe {
            let x = __lookup(-2, path);
            if x.fd == -1 {
                return -1;
            }
            let mut s = __empty();
            let e = path_filestat_get(x.fd, 1, x.p, x.n, &mut s);
            if e != 0 {
                return __done(&x, e);
            }
            if s.kind != 3 {
                return __done(&x, 54);
            }
            let (n, m) = (strlen(x.dir), if x.n == 1 && *x.p == 46 { 0 } else { x.n });
            let q = malloc(n + m + 3);
            if q as usize == 0 {
                return __done(&x, 48);
            }
            *q = 47;
            memcpy(q.add(1), x.dir, n);
            let mut k = n + 1;
            if n != 0 && m != 0 {
                *q.add(k) = 47;
                k += 1;
            }
            memcpy(q.add(k), x.p, m);
            *q.add(k + m) = 0;
            free(CWD);
            CWD = q;
            __done(&x, 0)
        }
    }
    /// Each part is looked at: links are followed, `..` goes back.
    fn realpath(path: *const u8, out: *mut u8) -> *mut u8 {
        unsafe {
            if path as usize == 0 {
                errno = 28;
                return __null();
            }
            if *path == 0 {
                errno = 44;
                return __null();
            }
            let mut rest = __absolute(path);
            let r = if out as usize != 0 { out } else { malloc(4096) };
            if rest as usize == 0 || r as usize == 0 {
                errno = 48;
                return __null();
            }
            let (mut n, mut at, mut links, mut e) = (0, 0, 0, 0);
            loop {
                while *rest.add(at) == 47 {
                    at += 1;
                }
                let mut k = 0;
                while *rest.add(at + k) != 0 && *rest.add(at + k) != 47 {
                    k += 1;
                }
                if k == 0 {
                    break;
                }
                let p = rest.add(at);
                at += k;
                if k == 1 && *p == 46 {
                    continue;
                }
                if k == 2 && *p == 46 && *p.add(1) == 46 {
                    while n > 0 {
                        n -= 1;
                        if *r.add(n) == 47 {
                            break;
                        }
                    }
                    continue;
                }
                if n + k + 2 > 4096 {
                    e = 37;
                    break;
                }
                let old = n;
                *r.add(n) = 47;
                memcpy(r.add(n + 1), p, k);
                n += k + 1;
                *r.add(n) = 0;
                let to = malloc(4097);
                if to as usize == 0 {
                    e = 48;
                    break;
                }
                let m = readlink(r, to, 4096);
                // No link: EINVAL.
                if m < 0 {
                    free(to);
                    if errno != 28 {
                        e = errno;
                        break;
                    }
                    continue;
                }
                links += 1;
                if links > 40 {
                    free(to);
                    e = 32;
                    break;
                }
                // What it says, and then the rest.
                let tail = strlen(rest.add(at));
                let q = malloc(m as usize + tail + 1);
                if q as usize == 0 {
                    free(to);
                    e = 48;
                    break;
                }
                memcpy(q, to, m as usize);
                memcpy(q.add(m as usize), rest.add(at), tail + 1);
                n = if m > 0 && *to == 47 { 0 } else { old };
                free(to);
                free(rest);
                rest = q;
                at = 0;
            }
            free(rest);
            if e != 0 {
                if out as usize == 0 {
                    free(r);
                }
                errno = e;
                return __null();
            }
            if n == 0 {
                *r = 47;
                n = 1;
            }
            *r.add(n) = 0;
            r
        }
    }

    // Directories.
    fn fdopendir(fd: i32) -> *mut Dir {
        unsafe {
            let mut s = __empty();
            let e = fd_filestat_get(fd, &mut s);
            if e != 0 || s.kind != 3 {
                errno = if e != 0 { e } else { 54 };
                return 0 as *mut Dir;
            }
            let d = malloc(4456) as *mut Dir;
            if d as usize == 0 {
                errno = 48;
                return d;
            }
            (*d).fd = fd;
            (*d).cookie = 0;
            (*d).at = 0;
            (*d).n = 0;
            (*d).last = false;
            d
        }
    }
    // O_RDONLY | O_NONBLOCK | O_DIRECTORY
    fn opendir(path: *const u8) -> *mut Dir {
        let fd = open(path, 0x04002004, 0 as *const i32);
        if fd < 0 {
            return 0 as *mut Dir;
        }
        let d = fdopendir(fd);
        if d as usize == 0 {
            let e = unsafe { errno };
            close(fd);
            __set(e);
        }
        d
    }
    fn dirfd(d: *mut Dir) -> i32 {
        unsafe { (*d).fd }
    }
    fn closedir(d: *mut Dir) -> i32 {
        unsafe {
            let fd = (*d).fd;
            free(d as *mut u8);
            close(fd)
        }
    }
    fn rewinddir(d: *mut Dir) {
        unsafe {
            (*d).cookie = 0;
            (*d).at = 0;
            (*d).n = 0;
            (*d).last = false;
        }
    }
    fn readdir(d: *mut Dir) -> *mut u8 {
        unsafe {
            let b = &mut (*d).buf[0] as *mut u64 as *mut u8;
            loop {
                let (left, p) = ((*d).n - (*d).at, b.add((*d).at));
                // Entries stand next to each other, at any address; the last may be cut off.
                let mut e = Entry { next: 0, ino: 0, n: 0, kind: 0 };
                if left >= 24 {
                    memcpy(&mut e as *mut Entry as *mut u8, p, 24);
                }
                if left >= 24 && left - 24 >= e.n as usize {
                    (*d).at += 24 + e.n as usize;
                    (*d).cookie = e.next;
                    let n = e.n as usize;
                    if n > 300 {
                        errno = 37;
                        return __null();
                    }
                    let o = &mut (*d).out[0] as *mut u64 as *mut u8;
                    memcpy(o.add(9), p.add(24), n);
                    *o.add(9 + n) = 0;
                    // Some hosts say only here what a directory's list leaves out.
                    if e.ino == 0 && !(n == 2 && *o.add(9) == 46 && *o.add(10) == 46) {
                        let mut s = __empty();
                        let x = path_filestat_get((*d).fd, 0, o.add(9), n, &mut s);
                        // Gone in the meantime.
                        if x == 44 {
                            continue;
                        }
                        if x != 0 {
                            errno = x;
                            return __null();
                        }
                        e.ino = s.ino;
                        e.kind = s.kind;
                    }
                    *(o as *mut u64) = e.ino;
                    *o.add(8) = if e.kind == 5 { 20 } else { e.kind };
                    return o;
                }
                if (*d).last {
                    return __null();
                }
                let mut n = 0;
                let x = fd_readdir((*d).fd, b, 4096, (*d).cookie as i64, &mut n);
                if x != 0 {
                    errno = x;
                    return __null();
                }
                (*d).at = 0;
                (*d).n = n;
                (*d).last = n < 4096;
            }
        }
    }

    static ERRORS: &str = "Success\0Argument list too long\0Permission denied\0Address in use\0Address not \
        available\0Address family not supported by protocol\0Resource temporarily unavailable\0Operation already in \
        progress\0Bad file descriptor\0Bad message\0Resource busy\0Operation canceled\0No child process\0Connection \
        aborted\0Connection refused\0Connection reset by peer\0Resource deadlock would occur\0Destination address \
        required\0Domain error\0Quota exceeded\0File exists\0Bad address\0File too large\0Host is \
        unreachable\0Identifier removed\0Illegal byte sequence\0Operation in progress\0Interrupted system \
        call\0Invalid argument\0I/O error\0Socket is connected\0Is a directory\0Symbolic link loop\0No file \
        descriptors available\0Too many links\0Message too large\0Multihop attempted\0Filename too long\0Network is \
        down\0Connection reset by network\0Network unreachable\0Too many open files in system\0No buffer space \
        available\0No such device\0No such file or directory\0Exec format error\0No locks available\0Link has been \
        severed\0Out of memory\0No message of desired type\0Protocol not available\0No space left on device\0Function \
        not implemented\0Socket not connected\0Not a directory\0Directory not empty\0State not recoverable\0Not a \
        socket\0Not supported\0Not a tty\0No such device or address\0Value too large for data type\0Previous owner \
        died\0Operation not permitted\0Broken pipe\0Protocol error\0Protocol not supported\0Protocol wrong type for \
        socket\0Result not representable\0Read-only file system\0Invalid seek\0No such process\0Stale file \
        handle\0Operation timed out\0Text file busy\0Cross-device link\0Capabilities insufficient\0";
    fn strerror(e: i32) -> *const u8 {
        unsafe {
            let mut p = ERRORS as *const str as *const u8;
            let mut i = if e < 0 || e > 76 { 0 } else { e };
            while i > 0 {
                p = p.add(strlen(p) + 1);
                i -= 1;
            }
            p
        }
    }
    fn strerror_r(e: i32, p: *mut u8, n: usize) -> i32 {
        unsafe {
            let s = strerror(e);
            let k = strlen(s);
            if k >= n {
                if n != 0 {
                    memcpy(p, s, n - 1);
                    *p.add(n - 1) = 0;
                }
                return 68;
            }
            memcpy(p, s, k + 1);
            0
        }
    }
}
