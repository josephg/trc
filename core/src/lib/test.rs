/// What a program made with `--test` runs, see docs/design/cargo-test.md. `Fx::tests` makes: `add(..)` for each test, `start(..)`, `if next() { result(TEST()) }` for each test, `finish()`.
mod testing {
    use crate::{process::{exit, Termination}, string::String, vec::Vec};

    #[cfg(unix)]
    mod sys {
        use crate::vec::Vec;
        unsafe extern "C" {
            fn fork() -> i32; fn pipe(p: *mut i32) -> i32; fn dup2(a: i32, b: i32) -> i32; fn close(f: i32) -> i32; fn read(f: i32, p: *mut u8, n: usize) -> isize; fn waitpid(p: i32, s: *mut i32, o: i32) -> i32;
            fn getenv(n: *const u8) -> *const u8; fn isatty(f: i32) -> i32; fn gettimeofday(t: *mut i64, z: *mut u8) -> i32;
        }
        pub const ALONE: bool = true;
        /// In the child: `None`. In its parent: how it ended (its code, or the signal below 0) and what it wrote. With `through` only to the second output, and that is passed on at once.
        /// Last what `tell` says of the panic that ended it, if it has to have `expected` in its message.
        pub(super) fn child(through: Option<(&str, bool)>, expected: &'static str) -> Option<(i32, Vec<u8>, Vec<u8>)> {
            let (mut q, mut told) = ([0; 2], Vec::new());
            let (mut p, mut out, mut b) = ([0; 2], Vec::new(), [0; 4096]);
            unsafe {
                if pipe(&raw mut p as *mut i32) != 0 || pipe(&raw mut q as *mut i32) != 0 { panic!("cannot make a pipe"); }
                let id = fork();
                if id < 0 { panic!("cannot start a process"); }
                // A Mac takes the stack for the handler from who is forked.
                if id == 0 { crate::process::overflow::watch(); if through.is_none() { dup2(p[1], 1); crate::stdio::at_once(); } dup2(p[1], 2); close(p[0]); close(p[1]); close(q[0]); WANT = (q[1], expected); #[cfg(panic = "unwind")] if !expected.is_empty() { crate::unwind_::imp::LAST = Some(tell); } return None; }
                close(p[1]); close(q[1]);
                loop {
                    let n = read(p[0], &raw mut b as *mut u8, 4096);
                    if n <= 0 { break; }
                    if let Some((name, noted)) = through { crate::stdio::raw(2, &super::named(&b[..n as usize], name, noted)); }
                    out.extend_from_slice(&b[..n as usize]);
                }
                close(p[0]);
                loop { let n = read(q[0], &raw mut b as *mut u8, 4096); if n <= 0 { break; } told.extend_from_slice(&b[..n as usize]); }
                close(q[0]);
                let mut s = 0;
                while waitpid(id, &mut s, 0) != id {}
                Some((if s & 127 == 0 { s >> 8 & 255 } else { -(s & 127) }, out, told))
            }
        }
        /// Where to `tell` it, and what is expected.
        static mut WANT: (i32, &str) = (0, "");
        /// `y`: it is there; `s` and the message; `n` and the type of something else. Not so long that a pipe cannot hold it.
        #[cfg(panic = "unwind")]
        fn tell(p: &(dyn crate::any::Any + Send)) {
            let (f, want) = unsafe { WANT };
            let s = p.downcast_ref::<&'static str>().copied().or_else(|| p.downcast_ref::<crate::string::String>().map(|s| s.as_str()));
            let t = match s { Some(s) if super::find(s.as_bytes(), want.as_bytes()).is_some() => super::text(format_args!("y")), Some(s) => super::text(format_args!("s{s}")), None => super::text(format_args!("n{:?}", p.type_id())) };
            crate::stdio::raw(f, &t.as_bytes()[..t.len().min(16000)]);
        }
        pub unsafe fn text(p: *const u8) -> &'static [u8] { unsafe { let mut n = 0; while *p.add(n) != 0 { n += 1; } crate::slice::from_raw_parts(p, n) } }
        /// `name` ends with a 0.
        pub fn env(name: &str) -> Option<&'static [u8]> { unsafe { let p = getenv(name.as_ptr()); if p.is_null() { None } else { Some(text(p)) } } }
        pub fn args(n: usize, p: *const *const u8) -> Vec<&'static [u8]> { unsafe { (1..n).map(|i| text(*p.add(i))).collect() } }
        pub fn screen() -> bool { unsafe { isatty(1) != 0 } }
        /// In microseconds.
        pub fn now() -> i64 { let mut t = [0; 2]; unsafe { gettimeofday(&raw mut t as *mut i64, 0 as *mut u8); } t[0] * 1_000_000 + (t[1] & 0xffff_ffff) }
    }
    #[cfg(not(unix))]
    mod sys {
        use crate::vec::Vec;
        #[cfg(target_os = "wasi")]
        #[link(wasm_import_module = "wasi_snapshot_preview1")]
        unsafe extern "C" { fn args_sizes_get(n: *mut usize, z: *mut usize) -> i32; fn args_get(p: *mut *const u8, b: *mut u8) -> i32; fn clock_time_get(id: i32, precision: i64, t: *mut i64) -> i32; }
        /// There are no processes: a test that fails ends the program.
        pub const ALONE: bool = false;
        pub(super) fn child(_: Option<(&str, bool)>, _: &str) -> Option<(i32, Vec<u8>, Vec<u8>)> { None }
        pub fn env(_: &str) -> Option<&'static [u8]> { None }
        #[cfg(target_os = "wasi")]
        pub fn args(_: usize, _: *const *const u8) -> Vec<&'static [u8]> {
            let (mut n, mut z) = (0, 0);
            unsafe {
                if args_sizes_get(&mut n, &mut z) != 0 || n == 0 { return Vec::new(); }
                let (mut p, b) = (Vec::with_capacity(n), { let mut b = Vec::new(); b.resize(z, 0u8); crate::boxed::Box::leak(b.into_boxed_slice()) });
                p.resize(n, 0 as *const u8);
                if args_get(p.as_mut_ptr(), b.as_mut_ptr()) != 0 { return Vec::new(); }
                p[1..].iter().map(|p| { let mut n = 0; while *p.add(n) != 0 { n += 1; } crate::slice::from_raw_parts(*p, n) }).collect()
            }
        }
        #[cfg(not(target_os = "wasi"))]
        pub fn args(_: usize, _: *const *const u8) -> Vec<&'static [u8]> { Vec::new() }
        pub fn screen() -> bool { false }
        #[cfg(target_os = "wasi")]
        pub fn now() -> i64 { let mut t = 0; unsafe { clock_time_get(1, 0, &mut t); } t / 1000 }
        #[cfg(not(target_os = "wasi"))]
        pub fn now() -> i64 { 0 }
    }

    /// `flags`: 1 `#[ignore]`, 2 `#[should_panic]`, 4 it was asked for.
    struct One { name: &'static str, flags: u32, why: &'static str, expected: &'static str, place: &'static str }
    struct Done { test: usize, failed: bool, out: Vec<u8> }
    #[lang = "tests"]
    pub struct Tests { all: Vec<One>, at: usize, quiet: bool, through: bool, show: bool, color: bool, noted: bool, column: usize, count: usize, total: usize, passed: usize, failed: usize, ignored: usize, out: usize, done: Vec<Done>, began: i64 }
    static mut T: Tests = Tests { all: Vec::new(), at: 0, quiet: false, through: false, show: false, color: false, noted: false, column: 0, count: 0, total: 0, passed: 0, failed: 0, ignored: 0, out: 0, done: Vec::new(), began: 0 };
    fn text(a: crate::fmt::Arguments<'_>) -> String { crate::string::format(a) }
    fn say(s: &str) { crate::stdio::raw(1, s.as_bytes()); }
    fn wrong(s: String) -> ! { crate::stdio::_eprint(format_args!("error: {s}\n")); exit(101) }
    fn find(t: &[u8], s: &[u8]) -> Option<usize> { if s.is_empty() { return Some(0); } (0..t.len()).find(|i| t[*i..].starts_with(s)) }
    fn plural(n: usize, s: &str) -> String { text(format_args!("{n} {s}{}", if n == 1 { "" } else { "s" })) }

    impl Tests {
        fn add(name: &'static str, flags: u32, why: &'static str, expected: &'static str, place: &'static str) { unsafe { (*&raw mut T).all.push(One { name, flags, why, expected, place }); } }
        /// Reads the arguments of the program.
        fn start(n: usize, p: *const *const u8) { #[cfg(unix)] crate::process::__program_begin(); unsafe { (*&raw mut T).begin(sys::args(n, p)); } }
        fn begin(&mut self, args: Vec<&'static [u8]>) {
            let (mut filters, mut skip, mut exact, mut ignored, mut all, mut list, mut free) = (Vec::<&[u8]>::new(), Vec::<&[u8]>::new(), false, false, false, false, false);
            self.color = sys::screen();
            self.through = sys::env("RUST_TEST_NOCAPTURE\0").is_some_and(|v| v != b"0");
            let mut l = args.into_iter();
            while let Some(a) = l.next() {
                if free || !a.starts_with(b"-") || a == b"-" { filters.push(a); continue; }
                let (name, given) = match a.iter().position(|c| *c == b'=').filter(|_| a.starts_with(b"--")) { Some(i) => (&a[..i], Some(&a[i + 1..])), None => (a, None) };
                let opt = String::from_utf8_lossy(name);
                let mut value = || given.or_else(|| l.next()).unwrap_or_else(|| wrong(text(format_args!("Argument to option '{}' missing", opt.trim_start_matches('-')))));
                match name {
                    b"--" => free = true,
                    b"--exact" => exact = true, b"--ignored" => ignored = true, b"--include-ignored" => all = true, b"--list" => list = true, b"--test" => {}
                    b"--nocapture" | b"--no-capture" => self.through = true, b"--show-output" => self.show = true, b"-q" | b"--quiet" => self.quiet = true,
                    b"--skip" => { let v = value(); skip.push(v); }
                    // They run one after the other.
                    b"--test-threads" => { let v = value(); match crate::str::from_utf8(v).ok().and_then(|v| v.parse::<usize>().ok()) { Some(0) => wrong(String::from("argument for --test-threads must not be 0")), Some(_) => {} None => wrong(text(format_args!("argument for --test-threads must be a number > 0 (error: invalid digit found in string)"))) } }
                    b"--color" => { let v = value(); self.color = match v { b"always" => true, b"never" => false, b"auto" => self.color, v => wrong(text(format_args!("argument for --color must be auto, always, or never (was {})", String::from_utf8_lossy(v)))) }; }
                    b"--format" => { let v = value(); match v { b"pretty" => self.quiet = false, b"terse" => self.quiet = true, b"json" | b"junit" => wrong(text(format_args!("The \"{}\" format is only accepted on the nightly compiler with -Z unstable-options", String::from_utf8_lossy(v)))), v => wrong(text(format_args!("argument for --format must be pretty, terse, json or junit (was {})", String::from_utf8_lossy(v)))) } }
                    _ => wrong(text(format_args!("Unrecognized option: '{}'", opt.trim_start_matches('-')))),
                }
            }
            // rustc's asks terminfo, which knows nothing of a terminal without a name.
            self.color &= sys::env("TERM\0").is_some_and(|t| t != b"" && t != b"dumb");
            if let Some(v) = sys::env("RUST_TEST_THREADS\0") { if !crate::str::from_utf8(v).ok().and_then(|v| v.parse::<usize>().ok()).is_some_and(|n| n > 0) { panic!("RUST_TEST_THREADS is `{}`, should be a positive integer.", String::from_utf8_lossy(v)); } }
            if ignored && all { wrong(String::from("the options --include-ignored and --ignored are mutually exclusive")); }
            for t in &mut self.all {
                let name = t.name.as_bytes();
                let hit = |f: &&[u8]| if exact { name == *f } else { find(name, f).is_some() };
                if (filters.is_empty() || filters.iter().any(hit)) && !skip.iter().any(hit) && (!ignored || t.flags & 1 != 0) { t.flags |= 4; self.total += 1; if ignored || all { t.flags &= !1; } }
            }
            self.out = self.all.len() - self.total;
            if list {
                for t in &self.all { if t.flags & 4 != 0 { say(t.name); say(": test\n"); } }
                if !self.quiet { if self.total != 0 { say("\n"); } say(&text(format_args!("{}, 0 benchmarks\n", plural(self.total, "test")))); }
                exit(0);
            }
            say(&text(format_args!("\nrunning {}\n", plural(self.total, "test"))));
            self.began = sys::now();
        }
        fn word(&self, s: &str, color: u8) { if self.color { say(&text(format_args!("\x1b[3{color}m{s}\x1b(B\x1b[m"))); } else { say(s); } }
        fn progress(&mut self) { say(&text(format_args!(" {}/{}\n", self.count, self.total))); self.column = 0; }
        fn tell(&mut self, test: usize, s: &str, color: u8) {
            if !self.quiet { self.word(s, color); return say("\n"); }
            self.count += 1;
            if color == 1 { self.count -= 1; if self.column != 0 { self.progress(); } self.count += 1; say(self.all[test].name); say(" --- "); self.word("FAILED", 1); return say("\n"); }
            self.word(if color == 2 { "." } else { "i" }, color);
            self.column += 1;
            if self.column == 87 { self.progress(); }
        }
        /// Is the next test to be run here? If it runs in a process of its own, only that one is told so.
        fn next() -> bool { unsafe { (*&raw mut T).turn() } }
        fn turn(&mut self) -> bool {
            let i = self.at;
            self.at += 1;
            let t = &self.all[i];
            if t.flags & 4 == 0 { return false; }
            let must = t.flags & 2 != 0;
            if !self.quiet { say(&text(format_args!("test {}{} ... ", t.name, if must { " - should panic" } else { "" }))); }
            if t.flags & 1 != 0 || must && !sys::ALONE { self.ignored += 1; let s = if t.why.is_empty() || t.flags & 1 == 0 { String::from("ignored") } else { text(format_args!("ignored, {}", t.why)) }; self.tell(i, &s, 3); return false; }
            let (name, expected, place) = (t.name, t.expected, t.place);
            let Some((code, mut out, told)) = sys::child(self.through.then_some((name, self.noted)), if must { expected } else { "" }) else { return true };
            // Without unwinding only what it has printed tells.
            let said = match told.first() { Some(b's') => told[1..].to_vec(), Some(b'y') => Vec::from(expected.as_bytes()), _ => message(&out).to_vec() };
            out = named(&out, name, self.noted);
            if find(&out, NOTE).is_some() { self.noted = true; }
            let mut failed = code != 0;
            let more = if must {
                failed = code != 101;
                if failed { if code == 0 { text(format_args!("note: test did not panic as expected at {place}")) } else { ended(code) } }
                else if told.first() == Some(&b'n') { failed = true; text(format_args!("note: expected panic with string value,\n found non-string value: `{}`\n     expected substring: {expected:?}", String::from_utf8_lossy(&told[1..]))) }
                else if let Some((said, false)) = (!expected.is_empty()).then(|| (&said, find(&said, expected.as_bytes()).is_some())) { failed = true; text(format_args!("note: panic did not contain expected string\n      panic message: {:?}\n expected substring: {expected:?}", String::from_utf8_lossy(&said))) }
                else { String::new() }
            } else if code != 0 && code != 101 { ended(code) } else { String::new() };
            if self.through { out.clear(); }
            out.extend_from_slice(more.as_bytes());
            if failed { self.failed += 1; self.tell(i, "FAILED", 1); } else { self.passed += 1; self.tell(i, "ok", 2); }
            if failed || self.show { self.done.push(Done { test: i, failed, out }); }
            false
        }
        /// What a test gave back.
        fn result<R: Termination>(x: R) {
            let c = x.report().code();
            if c != 0 { exit(101); }
            if sys::ALONE { exit(0); }
            crate::stdio::flush();
            unsafe { let t = &mut *&raw mut T; t.passed += 1; let i = t.at - 1; t.tell(i, "ok", 2); }
        }
        fn list(&self, failed: bool, what: &str) {
            say(&text(format_args!("\n{what}:\n")));
            let mut first = true;
            for d in self.done.iter().filter(|d| d.failed == failed && !d.out.is_empty()) {
                if first { say("\n"); } first = false;
                say(&text(format_args!("---- {} stdout ----\n", self.all[d.test].name))); crate::stdio::raw(1, &d.out); say("\n");
            }
            say(&text(format_args!("\n{what}:\n")));
            for d in self.done.iter().filter(|d| d.failed == failed) { say(&text(format_args!("    {}\n", self.all[d.test].name))); }
        }
        fn finish() { unsafe { (*&raw mut T).end() } }
        fn end(&mut self) {
            if self.show { self.list(false, "successes"); }
            if self.failed != 0 { self.list(true, "failures"); }
            let t = (sys::now() - self.began + 5000) / 10_000;
            say("\ntest result: ");
            if self.failed == 0 { self.word("ok", 2); } else { self.word("FAILED", 1); }
            say(&text(format_args!(". {} passed; {} failed; {} ignored; 0 measured; {} filtered out; finished in {}.{:02}s\n\n", self.passed, self.failed, self.ignored, self.out, t / 100, t % 100)));
            if self.quiet && self.total == 1 && self.ignored == 1 { if let Some(t) = self.all.iter().find(|t| t.flags & 5 == 5 && !t.why.is_empty()) { say(&text(format_args!("test: {}, ignore_message: {}\n\n", t.name, t.why))); } }
            exit(if self.failed == 0 { 0 } else { 101 });
        }
    }
    /// The program has one thread, but with rustc each test has one of its own.
    fn named(out: &[u8], name: &str, noted: bool) -> Vec<u8> {
        let mut l = Vec::from(out);
        // It may come in parts.
        if let Some(p) = find(out, b"\nthread 'main' ") { l.truncate(p + 9); l.extend_from_slice(name.as_bytes()); l.extend_from_slice(&out[p + 13..]); }
        // Only the first panic of a program has it.
        if let (true, Some(p)) = (noted, find(&l, NOTE)) { l.drain(p..p + NOTE.len()); }
        l
    }
    const NOTE: &[u8] = b"note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace\n";
    fn ended(code: i32) -> String { if code < 0 { text(format_args!("note: child process exited with signal {}", -code)) } else { text(format_args!("note: got unexpected return code {code}")) } }
    /// The message of the panic in what a test wrote: from the line behind its place to the note.
    fn message(out: &[u8]) -> &[u8] {
        let Some(p) = find(out, b"' panicked at ") else { return &[] };
        let m = &out[p..]; let m = &m[m.iter().position(|c| *c == b'\n').map_or(m.len(), |i| i + 1)..];
        &m[..find(m, b"\nnote: run with `RUST_BACKTRACE").unwrap_or(m.len())]
    }
}
