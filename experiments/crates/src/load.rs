//! The module tree of a crate: files are read, lexed and looked through for `mod x;` by several threads, while others wait for what these find.
//! `cfg` is decided where attributes are met. Nothing in the result depends on scheduling once `join` has put the files in order.
use crate::{lex::*, opt, par::par, util::*};
use std::{collections::VecDeque, path::{Path, PathBuf}, sync::{atomic::{AtomicU32, AtomicUsize, Ordering::*}, Mutex}, time::Instant};

/// What is set, as pairs of symbols (name, value or 0), so that deciding a predicate reads no text.
pub struct Cfg { set: Vec<(u32, u32)>, all: u32, any: u32, not: u32, cfg: u32, cfg_attr: u32, path: u32, select: u32, cfg_if: u32 }
/// Text in front of the source, for names that the compiler itself needs.
fn sym(syms: &Syms, src: *mut u8, at: &mut usize, t: &str, lit: bool) -> u32 {
    unsafe { std::ptr::copy_nonoverlapping(t.as_ptr(), src.add(*at), t.len()); }
    let o = *at; *at += t.len() + 16;
    let s = unsafe { std::slice::from_raw_parts(src, *at + 128) };
    syms.intern(key_of(s, o, t.len()) | (lit as u64) << 63, o as u32)
}
impl Cfg {
    pub fn new(syms: &Syms, src: *mut u8, at: &mut usize, l: &[String]) -> Self {
        let mut n = |t: &str, lit| sym(syms, src, at, t, lit);
        Cfg { set: l.iter().map(|x| match x.split_once('=') { Some((a, b)) => (n(a, false), n(&format!("\"{}\"", b.trim_matches('"')), true)), None => (n(x, false), 0) }).collect(),
            all: n("all", false), any: n("any", false), not: n("not", false), cfg: n("cfg", false), cfg_attr: n("cfg_attr", false), path: n("path", false), select: n("cfg_select", false), cfg_if: n("cfg_if", false) }
    }
    /// The predicate at `*q`; moves `*q` past it.
    pub fn eval(&self, t: &dyn Fn(u32) -> u32, q: &mut u32) -> bool {
        let x = t(*q); *q += 1;
        if x == kw(s::TRUE) || x == kw(s::FALSE) { return x == kw(s::TRUE); }
        let n = x >> 6;
        if t(*q) & 63 == k::LP {
            let e = *q + (t(*q) >> 6); *q += 1;
            let (mut a, mut o) = (true, false);
            while *q < e { let r = self.eval(t, q); a &= r; o |= r; if t(*q) == k::COMMA { *q += 1; } }
            *q = e + 1;
            return if n == self.all { a } else if n == self.any { o } else if n == self.not { !o } else { false };
        }
        let v = if t(*q) == k::EQ { *q += 2; t(*q - 1) >> 6 } else { 0 };
        self.set.contains(&(n, v))
    }
}
#[derive(Clone, Copy)]
pub struct Item { pub kind: u8, pub name: u32, pub tok: u32, pub module: u32 }
pub mod it { pub const MOD: u8 = 0; pub const FN: u8 = 1; pub const TYPE: u8 = 2; pub const IMPL: u8 = 3; pub const TIMPL: u8 = 4; pub const TRAIT: u8 = 5; pub const CONST: u8 = 6; pub const USE: u8 = 7; pub const MAC: u8 = 8; pub const CALL: u8 = 9; }
#[derive(Default, Clone)]
pub struct File { pub path: PathBuf, pub src: (u32, u32), pub tok: (u32, u32), pub items: Vec<Item>, /* (item, file) */ pub kids: Vec<(u32, u32)>, pub skipped: u32, pub cfgs: u32 }
struct Task { path: PathBuf, alt: Option<PathBuf>, dir: PathBuf, id: u32 }
/// Everything of one crate.
pub struct Crate { pub src: *mut u8, pub toks: *mut u32, pub syms: Syms, pub files: Vec<File>, pub cfg: Cfg, pub ntok: usize }
pub struct Shared { src: *mut u8, toks: *mut u32, srcn: Alone<AtomicUsize>, tokn: Alone<AtomicUsize>, syms: Syms, cfg: Cfg, queue: Mutex<VecDeque<Task>>, left: AtomicUsize, nfiles: AtomicU32, done: Mutex<Vec<(u32, File)>>, opens: AtomicUsize, maxopen: usize, errs: Mutex<Vec<String>> }
unsafe impl Sync for Shared {}
const SRC: usize = 1 << 28; // bytes of source at most
const PIECE: usize = 256 << 10;
extern "C" { fn open(p: *const std::ffi::c_char, f: i32, ...) -> i32; fn close(d: i32) -> i32; fn read(d: i32, b: *mut std::ffi::c_void, n: usize) -> isize; }

/// Where a worker reads its next file to, and where its tokens go: files follow each other closely in both.
#[derive(Default)]
struct Own { src: (usize, usize), tok: (usize, usize) }
struct Scan<'a> { sh: &'a Shared, f: &'a mut File, new: Vec<Task> }
impl Scan<'_> {
    #[inline]
    fn t(&self, p: u32) -> u32 { unsafe { *self.sh.toks.add(p as usize) } }
    /// Attributes at `p`: position after them, whether the item stays, and a `path`.
    fn attrs(&mut self, mut p: u32) -> (u32, bool, u32) {
        let (mut on, mut path) = (true, 0);
        while self.t(p) == k::HASH {
            p += 1; p += (self.t(p) == k::BANG) as u32;
            let end = p + (self.t(p) >> 6);
            self.attr(p + 1, end, &mut on, &mut path);
            p = end + 1;
        }
        (p, on, path)
    }
    fn attr(&mut self, q: u32, end: u32, on: &mut bool, path: &mut u32) {
        let c = &self.sh.cfg;
        let n = self.t(q) >> 6;
        if n == c.cfg { self.f.cfgs += 1; let mut q = q + 2; *on &= c.eval(&|p| self.t(p), &mut q); }
        else if n == c.path && self.t(q + 1) == k::EQ { *path = self.t(q + 2) >> 6; }
        else if n == c.cfg_attr {
            self.f.cfgs += 1;
            let mut q = q + 2;
            if !c.eval(&|p| self.t(p), &mut q) { return; }
            // The attributes it stands for, separated by commas.
            while q < end - 1 { q += 1; let s = q; while q < end - 1 && self.t(q) != k::COMMA { if matches!(self.t(q) & 63, k::LP | k::LB | k::LC) { q += self.t(q) >> 6; } q += 1; } if s < q { self.attr(s, q, on, path); } }
        }
    }
    /// The end of the item at `p` (after attributes), whatever it is: it need not parse.
    fn skip(&self, mut p: u32) -> u32 {
        let mut semi = false;
        let mut first = true;
        loop {
            let t = self.t(p);
            match t & 63 {
                k::EOF | k::RC | k::RP => return p,
                k::SEMI => return p + 1,
                k::LC if !semi => return p + (t >> 6) + 1,
                k::LP | k::LB | k::LC => p += t >> 6,
                k::KW if first => match t >> 6 {
                    s::PUB => { if self.t(p + 1) & 63 == k::LP { p += self.t(p + 1) >> 6; p += 1; } p += 1; continue; }
                    s::USE | s::STATIC | s::TYPE => semi = true,
                    s::CONST => semi = self.t(p + 2) == k::COLON || self.t(p + 1) == kw(s::MUT),
                    _ => {}
                },
                _ => {}
            }
            first = false;
            p += 1;
        }
    }
    fn items(&mut self, mut p: u32, end: u32, module: u32, dir: &Path) {
        while p < end {
            let start = p;
            let (q, on, path) = self.attrs(p);
            if q >= end { break; }
            if !on { self.f.skipped += 1; p = self.skip(q); continue; }
            p = q;
            if self.t(p) == kw(s::PUB) { p += 1; if self.t(p) & 63 == k::LP && self.t(p + 1) & 63 == k::KW { p += (self.t(p) >> 6) + 1; } }
            // Qualifiers in front of `fn`, `impl`, `trait`; contextual words count as names.
            let mut h = p;
            while (self.t(h) & 63 == k::KW && matches!(self.t(h) >> 6, s::UNSAFE | s::ASYNC | s::EXTERN) || self.t(h) & 63 == k::STR || self.t(h) == kw(s::CONST) && self.t(h + 1) & 63 == k::KW && self.t(h + 1) != kw(s::UNDERSCORE) || self.t(h) & 63 == k::IDENT && self.t(h + 1) & 63 == k::KW) && self.t(h + 1) & 63 != k::LC { h += 1; }
            let (t, name) = (self.t(h), self.t(h + 1) >> 6);
            let id = self.f.items.len() as u32;
            macro_rules! add { ($k:expr, $n:expr) => {{ let i = Item { kind: $k, name: $n, tok: h, module }; self.f.items.push(i) }}; }
            let (select, cfg_if) = (self.sh.cfg.select, self.sh.cfg.cfg_if);
            match t {
                x if x == kw(s::MOD) => {
                    add!(it::MOD, name);
                    let text = self.name(name).to_string();
                    if self.t(h + 2) & 63 == k::LC {
                        let e = h + 2 + (self.t(h + 2) >> 6);
                        let d = if path != 0 { dir.join(self.lit(path)) } else { dir.join(text) };
                        self.items(h + 3, e, id, &d);
                        p = e + 1; continue;
                    }
                    let kid = self.sh.nfiles.fetch_add(1, Relaxed);
                    self.f.kids.push((id, kid));
                    self.new.push(if path != 0 {
                        // Relative to the directory of the file; what it names counts as a `mod.rs`.
                        let f = if module == NONE { self.f.path.parent().unwrap().to_path_buf() } else { dir.to_path_buf() }.join(self.lit(path));
                        Task { dir: f.parent().unwrap().to_path_buf(), path: f, alt: None, id: kid }
                    } else { Task { path: dir.join(format!("{text}.rs")), alt: Some(dir.join(format!("{text}/mod.rs"))), dir: dir.join(text), id: kid } });
                    p = h + 3;
                }
                x if x == kw(s::FN) => { add!(it::FN, name); p = self.skip(h); }
                x if x == kw(s::STRUCT) || x == kw(s::ENUM) => { add!(it::TYPE, name); p = self.skip(h); }
                x if x == kw(s::CONST) || x == kw(s::STATIC) => { add!(it::CONST, name); p = self.skip(h); }
                x if x == kw(s::TYPE) => { add!(it::TYPE, name); p = self.skip(h); }
                x if x == kw(s::USE) => { add!(it::USE, 0); p = self.skip(h); }
                x if x == kw(s::EXTERN) && self.t(h + 1) == kw(s::CRATE) => { add!(it::USE, 0); p = self.skip(h); }
                x if x == kw(s::EXTERN) || x == kw(s::UNSAFE) => { let mut q = h; while self.t(q) & 63 != k::LC && self.t(q) != k::EOF { q += 1; } let e = q + (self.t(q) >> 6); self.items(q + 1, e, module, dir); p = e + 1; }
                x if x == kw(s::IMPL) || x == kw(s::TRAIT) => {
                    let e = self.skip(h);
                    if self.t(e - 1) & 63 != k::RC { p = e; continue; }
                    let mut q = h; let mut f = false; while self.t(q) & 63 != k::LC || self.t(q - 1) == k::LT { f |= self.t(q) == kw(s::FOR); q += if matches!(self.t(q) & 63, k::LP | k::LB | k::LC) { self.t(q) >> 6 } else { 0 } + 1; if q >= e { break; } }
                    self.f.items.push(Item { kind: if x == kw(s::TRAIT) { it::TRAIT } else if f { it::TIMPL } else { it::IMPL }, name, tok: h, module });
                    self.items(q + 1, e - 1, module, dir); p = e;
                }
                x if x & 63 == k::MACID && (x >> 6 == select || x >> 6 == cfg_if) && self.t(h + 2) & 63 == k::LC => {
                    let e = h + 2 + (self.t(h + 2) >> 6);
                    let sel = x >> 6 == select;
                    let mut q = h + 3;
                    while q < e {
                        // select: PRED `=>` {..}; cfg_if: `if #[cfg(PRED)]` {..} `else` ..
                        let mut r = true;
                        if sel { if self.t(q) == kw(s::UNDERSCORE) { q += 1; } else { r = self.sh.cfg.eval(&|p| self.t(p), &mut q); } q += 1; }
                        else { if self.t(q) == kw(s::ELSE) { q += 1; } if self.t(q) == kw(s::IF) { r = self.attrs(q + 1).1; q = q + 2 + (self.t(q + 2) >> 6) + 1; } }
                        if self.t(q) & 63 != k::LC { break; }
                        let z = q + (self.t(q) >> 6);
                        if r { self.items(q + 1, z, module, dir); break; }
                        q = z + 1; if self.t(q) == k::COMMA { q += 1; }
                    }
                    p = e + 1; if self.t(p) == k::SEMI { p += 1; }
                }
                x if x & 63 == k::MACID => { add!(if x >> 6 == s::MACRO_RULES { it::MAC } else { it::CALL }, if x >> 6 == s::MACRO_RULES { self.t(h + 2) >> 6 } else { x >> 6 }); p = self.skip(h); }
                _ => { p = self.skip(h).max(start + 1); }
            }
        }
    }
    fn name(&self, s: u32) -> &str { name(self.sh.src, &self.sh.syms, s) }
    fn lit(&self, s: u32) -> &str { let o = self.sh.syms.names.raw_get(s) as usize; let b = unsafe { std::slice::from_raw_parts(self.sh.src.add(o + 1), 4096) }; std::str::from_utf8(&b[..b.iter().position(|c| *c == b'"').unwrap()]).unwrap() }
}
pub fn name(src: *mut u8, syms: &Syms, s: u32) -> &str {
    if s < s::NPRE { return PRE[s as usize]; }
    let o = syms.names.raw_get(s) as usize;
    let b = unsafe { std::slice::from_raw_parts(src.add(o), 256) };
    std::str::from_utf8(&b[..b.iter().position(|c| !c.is_ascii_alphanumeric() && *c != b'_').unwrap_or(0)]).unwrap()
}
impl Shared {
    fn one(&self, own: &mut Own, t: Task) {
        use std::os::unix::ffi::OsStrExt;
        let mut f = File { path: t.path, ..Default::default() };
        let get = |p: &Path| { let mut b = p.as_os_str().as_bytes().to_vec(); b.push(0); unsafe { open(b.as_ptr() as *const _, 0) } };
        while self.maxopen != 0 && self.opens.fetch_add(1, AcqRel) >= self.maxopen { self.opens.fetch_sub(1, AcqRel); std::hint::spin_loop(); }
        let mut fd = get(&f.path);
        let mut dir = t.dir;
        if fd < 0 { if let Some(a) = t.alt { fd = get(&a); dir = a.parent().unwrap().to_path_buf(); f.path = a; } }
        if self.maxopen != 0 { self.opens.fetch_sub(1, AcqRel); }
        if fd < 0 { self.errs.lock().unwrap().push(format!("{}: not found", f.path.display())); self.done.lock().unwrap().push((t.id, f)); return; }
        let n = loop {
            let room = own.src.1.saturating_sub(own.src.0 + 128);
            // Without the size of the file: if it fills the rest of the piece, it goes to a larger one.
            if room >= 4096 {
                let n = unsafe { read(fd, self.src.add(own.src.0) as *mut _, room) } as usize;
                if n < room { break n; }
            }
            let k = PIECE.max(room * 4); let a = self.srcn.0.fetch_add(k, Relaxed); assert!(a + k < SRC); own.src = (a, a + k);
            extern "C" { fn lseek(d: i32, o: i64, w: i32) -> i64; }
            unsafe { lseek(fd, 0, 0); }
        };
        unsafe { close(fd); }
        // What was read before may have been longer.
        unsafe { self.src.add(own.src.0 + n).write_bytes(0, 128); }
        f.src = (own.src.0 as u32, (own.src.0 + n) as u32);
        own.src.0 = (own.src.0 + n + 128 + 63) & !63;
        if own.tok.0 + n + 2 > own.tok.1 { let k = PIECE.max(n + 2); let a = self.tokn.0.fetch_add(k, Relaxed); own.tok = (a, a + k); }
        let src = unsafe { std::slice::from_raw_parts(self.src, f.src.1 as usize + 128) };
        // `lex` looks for the end of its last literal at the end of `src`.
        match lex(src, f.src.0 as usize, f.src.1 as usize, unsafe { self.toks.add(own.tok.0) }, &self.syms, None, None) {
            Ok(c) => { f.tok = (own.tok.0 as u32, c as u32); own.tok.0 += c + 1; }
            Err(e) => { let l = src[f.src.0 as usize..e.0].iter().filter(|c| **c == b'\n').count() + 1; self.errs.lock().unwrap().push(format!("{}:{l}: {}", f.path.display(), e.1)); }
        }
        f.items = Vec::with_capacity(f.tok.1 as usize / 32);
        let (a, n) = f.tok;
        let mut sc = Scan { sh: self, f: &mut f, new: vec![] };
        sc.items(a, a + n, NONE, &dir);
        let new = sc.new;
        if !new.is_empty() { self.left.fetch_add(new.len(), AcqRel); self.queue.lock().unwrap().extend(new); }
        self.done.lock().unwrap().push((t.id, f));
    }
}
pub const NONE: u32 = u32::MAX;
pub fn cfgs(a: &[String]) -> Vec<String> {
    let mut l: Vec<String> = a.iter().enumerate().filter(|x| x.0 > 0 && a[x.0 - 1] == "--cfg").map(|x| x.1.clone()).collect();
    if l.is_empty() { l = ["unix", "target_os=macos", "target_family=unix", "target_vendor=apple", "target_arch=aarch64", "target_pointer_width=64", "target_endian=little", "target_env=", "panic=unwind", "target_has_atomic", "target_has_atomic=8", "target_has_atomic=16", "target_has_atomic=32", "target_has_atomic=64", "target_has_atomic=128", "target_has_atomic=ptr",
        "target_has_atomic_primitive_alignment=8", "target_has_atomic_primitive_alignment=16", "target_has_atomic_primitive_alignment=32", "target_has_atomic_primitive_alignment=64", "target_has_atomic_primitive_alignment=128", "target_has_atomic_primitive_alignment=ptr", "target_has_atomic_load_store", "target_has_atomic_load_store=8", "target_has_atomic_load_store=16", "target_has_atomic_load_store=32", "target_has_atomic_load_store=64", "target_has_atomic_load_store=128", "target_has_atomic_load_store=ptr", "target_thread_local", "feature=std", "feature=default"].map(String::from).to_vec(); }
    l
}
/// Reads the crate with root `root`. `all`: files to start with, without waiting until something names them (a guess).
pub fn load(roots: &[PathBuf], j: usize, cfg: &[String], maxopen: usize) -> Result<Crate, Vec<String>> {
    let src = reserve(SRC + 4096);
    let toks = reserve(2 * XMAX * 4) as *mut u32;
    let syms = Syms::new(1 << 15, 1 << 24, None);
    let mut at = 0;
    let cfg = Cfg::new(&syms, src, &mut at, cfg);
    let tasks: VecDeque<Task> = roots.iter().enumerate().map(|(i, r)| Task { dir: r.parent().unwrap().to_path_buf(), path: r.clone(), alt: None, id: i as u32 }).collect();
    let sh = Shared { src, toks, srcn: Alone(AtomicUsize::new(1 << 16)), tokn: Alone(AtomicUsize::new(16)), syms, cfg, left: AtomicUsize::new(tasks.len()), nfiles: AtomicU32::new(tasks.len() as u32), queue: Mutex::new(tasks), done: Mutex::new(vec![]), opens: AtomicUsize::new(0), maxopen, errs: Mutex::new(vec![]) };
    par(j, |_| {
        let mut own = Own::default();
        while sh.left.load(Acquire) != 0 {
            let t = sh.queue.lock().unwrap().pop_front();
            match t { Some(t) => { sh.one(&mut own, t); sh.left.fetch_sub(1, AcqRel); } None => std::thread::yield_now() }
        }
    });
    let e = sh.errs.into_inner().unwrap();
    let files = join(sh.done.into_inner().unwrap(), roots.len());
    if !e.is_empty() { return Err(e); }
    Ok(Crate { src, toks, ntok: sh.tokn.0.into_inner(), syms: sh.syms, files, cfg: sh.cfg })
}
/// Puts the files in the order in which one walk through the source would meet them: that depends on no thread.
fn join(done: Vec<(u32, File)>, roots: usize) -> Vec<File> {
    let mut by: Vec<Option<File>> = vec![None; done.len()];
    for (i, f) in done { by[i as usize] = Some(f); }
    let mut out: Vec<File> = Vec::with_capacity(by.len());
    let mut stack: Vec<(u32, u32)> = (0..roots as u32).rev().map(|i| (i, NONE)).collect(); // file, place that waits for its number
    let mut fix: Vec<(u32, u32, u32)> = vec![];
    while let Some((i, _)) = stack.pop() {
        let f = by[i as usize].take().unwrap();
        fix.push((i, out.len() as u32, 0));
        for k in f.kids.iter().rev() { stack.push((k.1, 0)); }
        out.push(f);
    }
    let mut num = vec![0; out.len()];
    for (old, new, _) in fix { num[old as usize] = new; }
    for f in &mut out { for k in &mut f.kids { k.1 = num[k.1 as usize]; } }
    out
}
pub fn main(a: &[String]) {
    let roots: Vec<PathBuf> = a.iter().take_while(|x| !x.starts_with('-')).map(PathBuf::from).collect();
    let (j, reps, mo) = (opt(a, "-j", 1), opt(a, "-n", 1), opt(a, "--opens", 0));
    let l = cfgs(a);
    let mut best = f64::MAX;
    for r in 0..reps {
        let t = Instant::now();
        let c = load(&roots, j, &l, mo);
        let d = t.elapsed().as_secs_f64() * 1e3;
        best = best.min(d);
        if r + 1 < reps { continue; }
        let c = match c { Ok(c) => c, Err(e) => { for x in &e { println!("{x}"); } println!("{} errors", e.len()); return; } };
        let mut n = [0usize; 10];
        for i in c.files.iter().flat_map(|f| &f.items) { n[i.kind as usize] += 1; }
        // A hash of the tokens by text, to compare runs.
        let mut h = 0u64;
        for f in &c.files { for i in f.tok.0..f.tok.0 + f.tok.1 { let t = unsafe { *c.toks.add(i as usize) }; h = mix(h ^ (t & 63) as u64 ^ if matches!(t & 63, k::IDENT | k::KW | k::MACID) { name(c.src, &c.syms, t >> 6).len() as u64 } else { 0 }, 0x9E37_79B9_7F4A_7C15); } for i in &f.items { h = mix(h ^ i.kind as u64 ^ (i.tok - f.tok.0) as u64, 77 << 50 | 13); } }
        println!("{} files, {:.2} MB, {} tokens, {} symbols, {} cfgs, {} items cfg'd out", c.files.len(), c.files.iter().map(|f| (f.src.1 - f.src.0) as usize).sum::<usize>() as f64 / 1e6, c.files.iter().map(|f| f.tok.1 as usize).sum::<usize>(), c.syms.count(), c.files.iter().map(|f| f.cfgs).sum::<u32>(), c.files.iter().map(|f| f.skipped).sum::<u32>());
        println!("modules {} fns {} types {} impls {} + {} of traits, traits {} consts {} uses {} macros {} calls {}   hash {h:016x}", n[0], n[1], n[2], n[3], n[4], n[5], n[6], n[7], n[8], n[9]);
        if a.iter().any(|x| x == "--list") { for f in &c.files { println!("{}", f.path.display()); } }
    }
    println!("-j {j}: {best:.2} ms (minimum of {reps})");
}
