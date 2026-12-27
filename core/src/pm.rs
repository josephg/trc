//! Macros that are programs of their own: finding them, running them, and what goes through the pipe. Design:
//! docs/design/proc-macros.md; frames: lib/proc_macro.rs.
//!  Nothing that comes from such a program is trusted: it may hang, end, or write rubbish. What it sends is checked
//! before it becomes tokens, and it has `limit` seconds for an answer. A program that did any of this is killed; the
//! next call starts another.
use crate::load::X0;
use crate::{
    glob::*,
    lex::*,
    mac::{Macro, Native, CTX, TOUCHES},
    util::map_shared,
};
use std::collections::{BTreeMap, HashMap};
use std::os::fd::AsRawFd;
use std::process::{Child, Command, Stdio};
use std::sync::{atomic::AtomicU64, Arc, Mutex, MutexGuard, RwLock};
use std::time::{Duration, Instant};

const MAGIC: u32 = 0x6d70_7264;
const HEAD: usize = 10;
const W_IDENT: u32 = 0;
const W_RAW: u32 = 1;
const W_ALONE: u32 = 2;
const W_JOINT: u32 = 3;
const W_LIT: u32 = 4;
const W_OPEN: u32 = 5;
const W_CLOSE: u32 = 6;
const F_CALL: u32 = 1;
const F_LEXED: u32 = 2;
const F_PLACE: u32 = 3;
const F_DONE: u32 = 4;
const F_PANIC: u32 = 5;
const F_LEX: u32 = 6;
const F_ASK: u32 = 7;
/// No more than this in a frame: bytes of text, tokens.
const MOST: (u32, u32) = (1 << 26, 1 << 25);
/// Spans below are the sites, those from here on the tokens of the call.
pub const SITES: u32 = 3;
/// In a span: nothing is between the token and the next.
const CLOSE: u32 = 1 << 31;
/// In the last token of a span that is asked for: that is a bracket, and its partner is meant.
const WHOLE: u32 = 1 << 29;

// ---------------------------------------------------------------- crates
/// A crate of macros: the name it has here, its file, its edition if that is known, and per macro kind, name and helper
/// attributes.
#[derive(Clone)]
pub struct Lib {
    pub name: String,
    pub path: String,
    edition: String,
    macros: Vec<(Native, String, String)>,
}
const TABLE: &str = "derust proc-macro 1\n";
/// The program that loads macros which rustc compiled, for tests: `DERUST_MACRO_HOST FILE` serves those in `FILE`, with
/// `--list` before it it prints the table.
fn host(path: &str) -> Option<String> {
    if path.ends_with(".so") || path.ends_with(".dylib") {
        std::env::var("DERUST_MACRO_HOST").ok().filter(|h| !h.is_empty())
    } else {
        None
    }
}
/// What macros are in the file at `path`; `None` if that is no crate of macros.
pub fn open(name: &str, path: &str) -> Option<Lib> {
    let file = std::fs::File::open(path).ok()?;
    let md = file.metadata().ok()?;
    if !md.is_file() || md.len() == 0 {
        return None;
    }
    let map = map_shared(&file, 0, md.len() as usize).ok()?;
    // It lies at a multiple of 16.
    let own;
    let text = match (0..map.len())
        .step_by(16)
        .map(|i| &map[i..])
        .find(|t| t.starts_with(TABLE.as_bytes()))
    {
        Some(t) => &t[..t.iter().position(|c| *c == 0)?],
        None => {
            let o = Command::new(host(path)?)
                .arg("--list")
                .arg(path)
                .stdin(Stdio::null())
                .stderr(Stdio::inherit())
                .output()
                .ok()?;
            own = o.stdout;
            &own[..]
        }
    };
    let (mut macros, mut edition) = (vec![], String::new());
    for l in std::str::from_utf8(text).ok()?.strip_prefix(TABLE)?.lines() {
        let (k, l) = l.split_once(' ')?;
        if k == "edition" {
            edition = l.into();
            continue;
        }
        let (n, h) = l.split_once(' ').unwrap_or((l, ""));
        if n.is_empty() || !n.bytes().all(|c| c == b'_' || c.is_ascii_alphanumeric() || c >= 128) {
            return None;
        }
        macros.push((
            match k {
                "derive" => Native::Derive,
                "attribute" => Native::Attribute,
                "bang" => Native::Bang,
                _ => return None,
            },
            n.into(),
            h.into(),
        ));
    }
    Some(Lib { name: name.into(), path: path.into(), edition, macros })
}
/// Where the file is now that was at `path` when a library was compiled: there, or in one of the directories to look
/// in.
pub fn locate(path: &str) -> Option<String> {
    if std::path::Path::new(path).exists() {
        return Some(path.into());
    }
    let name = std::path::Path::new(path).file_name()?;
    crate::image::DIRS
        .lock()
        .unwrap()
        .iter()
        .map(|d| std::path::Path::new(d).join(name))
        .find(|p| p.exists())
        .map(|p| p.to_string_lossy().into_owned())
}
/// The name of `vars` among the texts of a crate that is compiled again.
pub const VARS: &str = "<vars>";
/// What a macro may ask of where its crate is compiled: the variables that cargo sets for it, `NAME=VALUE` each with a
/// 0 behind it, and first the current directory. The image of the crate has them, as it may be compiled again for
/// another, whose variables are not the same.
pub fn vars(g: &G) -> String {
    if let Some(l) = &g.given {
        return l.get(VARS).map_or(String::new(), |t| String::from_utf8_lossy(t).into_owned());
    }
    let of_crate = |n: &str| {
        n == "OUT_DIR"
            || ["CARGO_PKG_", "CARGO_MANIFEST_", "CARGO_CRATE_", "CARGO_BIN_NAME", "CARGO_PRIMARY_PACKAGE"]
                .iter()
                .any(|x| n.starts_with(x))
    };
    let mut l: Vec<String> = g
        .vars()
        .into_iter()
        .filter(|x| of_crate(&x.0))
        .map(|(n, v)| format!("{n}={v}\0"))
        .collect();
    if l.is_empty() {
        return String::new();
    }
    l.sort_unstable();
    format!("{}\0{}", g.dir(), l.concat())
}
/// Runs `c` with these variables, and none of another crate.
#[cold]
fn with_vars(c: &mut Command, vars: &str) {
    let mut l = vars.split_terminator('\0');
    if let Some(dir) = l.next().filter(|d| std::path::Path::new(d).is_dir()) {
        c.current_dir(dir);
    }
    for (n, _) in std::env::vars_os() {
        if n.to_str().is_some_and(|n| n == "OUT_DIR" || n.starts_with("CARGO_")) {
            c.env_remove(n);
        }
    }
    for (n, v) in l.filter_map(|x| x.split_once('=')) {
        c.env(n, v);
    }
}
/// Enters what is in `l`: each crate is a module above all others that has only macros. Returns them, for the names in
/// the root.
pub fn enter(g: &G, l: &[Lib]) -> Vec<u32> {
    if l.is_empty() {
        return vec![];
    }
    g.syms.macs.store(true, Relaxed);
    l.iter()
        .map(|c| {
            let m = g.modules.push(Module::default());
            g.names.get_mut().reserve(c.macros.len());
            for (kind, name, helpers) in &c.macros {
                let sym = g.sym_of(name, false);
                let x = Box::leak(Box::new(Macro::foreign(
                    sym,
                    *kind,
                    g.new_text(format!("{}\0{helpers}\0{}\0", c.path, c.edition).as_bytes()),
                )));
                g.mac.defs.push(x.def());
                g.names.set(m, crate::mac::MACSYM | sym, 0, mkdef(d::MACRO, g.mac.add(x)));
                g.mac.paths.row(sym as usize).set(1);
            }
            m
        })
        .collect()
}
/// Does the crate with this id use foreign macros, or one that it depends on? Who depends on it may be led to those.
/// The image may hold a hundred others that do, as crates are put together for a program: they do not count, as all is
/// much slower with such macros. Whatever leads to a foreign macro, a `use` of a `use`, `#[macro_use]`, or a macro of a
/// dependency that writes the call, begins in a crate that names the one of macros, and that has it in `procs`. Were
/// one missed, `call` would refuse it.
#[cold]
pub fn reached_from(g: &G, id: u64) -> bool {
    // Each crate of a project has found that out for itself; their numbers are small.
    if let Some(l) = u16::try_from(id).ok().filter(|_| g.win.no != 0).and_then(crate::project::left) {
        return l.macros;
    }
    let mut due = vec![id];
    let mut seen = std::collections::HashSet::new();
    while let Some(id) = due.pop() {
        if !seen.insert(id) {
            continue;
        }
        // One that is not there may have some.
        let Some(c) = g.crates.iter().find(|c| c.id == id).filter(|c| c.procs.is_empty()) else {
            return true;
        };
        due.extend(c.externs.iter().map(|x| x.1));
    }
    false
}
/// The path of the program of a foreign macro, its helper attributes, and its edition if that is known.
fn parts<'g>(g: &'g G, m: &Macro) -> [&'g str; 3] {
    let mut l = g.lit(m.open).split(|c| *c == 0).map(|t| std::str::from_utf8(t).unwrap_or(""));
    [(); 3].map(|_| l.next().unwrap())
}
/// Bits of `Shared::shadow` that only the imports of the crate told.
/// By crate of a project, for all goes of it.
static HIDDEN: [std::sync::atomic::AtomicU32; crate::shared::CRATES] =
    [const { std::sync::atomic::AtomicU32::new(0) }; crate::shared::CRATES];
impl G {
    pub fn is_helper(&self, m: &Macro, name: &str) -> bool {
        parts(self, m)[1].split(' ').any(|h| h == name)
    }
    /// Is an import seen that gives a macro the name of a derive of the library or the like? What was read before did
    /// not know it.
    #[cold]
    pub fn renames(&self, name: u32) {
        let bit = crate::collect::derive_bit(self, name)
            .map(|b| 1 << b)
            .or_else(|| crate::attr::TESTS.iter().find(|x| x.0 == self.name(name)).map(|x| x.1));
        if let Some(b) = bit {
            if self.mac.shadow.peek() & b == 0 {
                HIDDEN[self.win.first as usize].fetch_or(b, Relaxed);
                crate::fail(0, "a renamed macro");
            }
        }
    }
    /// Did `renames` find one? Then all is done once more, and `note_foreign` knows.
    #[cold]
    pub fn renamed(&self) -> bool {
        self.mac.procs.peek() && HIDDEN[self.win.first as usize].load(Relaxed) & !self.mac.shadow.peek() != 0
    }
    /// Once all crates are known: the names that matter where attributes are read.
    #[cold]
    pub fn note_foreign(&self) {
        self.mac
            .shadow
            .put(self.mac.shadow.peek() | (HIDDEN[self.win.first as usize].load(Relaxed)));
        for i in self.all(&self.mac.defs) {
            let d = self.mac.defs[i];
            if !d.native.foreign() {
                continue;
            }
            let m = self.mac_of(i);
            if d.native == Native::Attribute {
                self.mac.attrs.get_mut().push(self.name(d.name).into());
                let known = crate::attr::TESTS.iter().find(|x| x.0 == self.name(d.name)).map_or(0, |x| x.1);
                self.mac.shadow.put(self.mac.shadow.peek() | known);
            }
            if d.native == Native::Derive {
                self.mac
                    .shadow
                    .put(self.mac.shadow.peek() | (crate::collect::derive_bit(self, d.name).map_or(0, |b| 1 << b)));
            }
            self.mac
                .helpers
                .get_mut()
                .extend(parts(self, m)[1].split(' ').filter(|h| !h.is_empty()).map(|h| h.to_string()));
        }
    }
}

// ---------------------------------------------------------------- processes
extern "C" {
    fn poll(p: *mut Poll, n: Nfds, ms: i32) -> i32;
    fn fcntl(f: i32, c: i32, ...) -> i32;
    fn read(f: i32, p: *mut std::ffi::c_void, n: usize) -> isize;
    fn write(f: i32, p: *const std::ffi::c_void, n: usize) -> isize;
}
#[cfg(target_os = "linux")]
type Nfds = u64;
#[cfg(not(target_os = "linux"))]
type Nfds = u32;
#[repr(C)]
struct Poll {
    fd: i32,
    want: i16,
    got: i16,
}
const IN: i16 = 1;
const OUT: i16 = 4;
/// A text that both sides know under its number: the token it is as an identifier (0: not known yet), and those it is
/// as a literal.
struct Text {
    t: String,
    id: u32,
    lit: Option<Vec<u32>>,
}
/// A running program. `ours`: numbers of texts by our symbols; `sent`: how many texts it knows.
struct Kid {
    /// Its program, and `version` of that when it was started.
    path: String,
    version: (u64, i64, i64, u64),
    child: Child,
    name: String,
    call: u32,
    texts: Vec<Text>,
    ours: HashMap<u32, u32>,
    sent: usize,
    end: Instant,
}
type Slot = Arc<Mutex<Option<Kid>>>;
/// Programs that did not answer in time: they get no second chance, as each would take that long.
static SLOW: Mutex<Vec<String>> = Mutex::new(vec![]);
static KIDS: Mutex<Vec<(String, Slot)>> = Mutex::new(vec![]);
/// Tokens as they go into an expansion, with their spans.
pub struct Made {
    pub t: Vec<u32>,
    pub s: Vec<u32>,
}
/// What the macros made, by the call (see `X::place`) and the macro: each is called once, by the walk in order.rs, and
/// what they made is read as often as it takes.
type Key = (u64, u32, u32);
/// The expansions between items, which stay: where they start and end, and what they are of (`X::place`).
static MADE: RwLock<BTreeMap<u32, (u32, u64)>> = RwLock::new(BTreeMap::new());
pub fn note(s: u32, e: u32, of: u64) {
    MADE.write().unwrap_or_else(|e| e.into_inner()).insert(s, (e, of));
}
/// The one that `p` is in: its start, and what it is of.
pub fn made(p: u32) -> Option<(u32, u64)> {
    MADE.read()
        .unwrap_or_else(|e| e.into_inner())
        .range(..=p)
        .next_back()
        .filter(|x| p < x.1 .0)
        .map(|(s, x)| (*s, x.1))
}
/// What macros of crates of another edition made: where it starts and ends, their edition, and the word that `side`
/// gives for `call_site`.
static EDITIONS: RwLock<BTreeMap<u32, (u32, &'static str, u32)>> = RwLock::new(BTreeMap::new());
static ANY_EDITION: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Notes the expansion of `m` at `s..e` for the call at `call`.
pub fn note_edition(g: &G, m: &Macro, s: u32, e: u32, call: u32) {
    let y = parts(g, m)[2];
    let Some(y) = ["2015", "2018", "2021", "2024"]
        .into_iter()
        .find(|x| *x == y && g.crates.last().unwrap().edition != y)
    else {
        return;
    };
    let mut l = EDITIONS.write().unwrap_or_else(|e| e.into_inner());
    // What was there before is gone.
    let old: Vec<u32> = l.range(s..e).map(|x| *x.0).collect();
    for x in old {
        l.remove(&x);
    }
    if let Some((_, x)) = l.range_mut(..s).next_back() {
        x.0 = x.0.min(s);
    }
    l.insert(s, (e, y, side(g, call, 0, &[], &[], 0)));
    ANY_EDITION.store(true, Relaxed);
}
#[inline]
pub fn any_edition() -> bool {
    ANY_EDITION.load(Relaxed)
}
/// The room `s..e` is used again: other tokens will be there, which are of no such macro.
pub fn forget_editions(s: u32, e: u32) {
    if !ANY_EDITION.load(Relaxed) {
        return;
    }
    let mut l = EDITIONS.write().unwrap_or_else(|e| e.into_inner());
    let old: Vec<u32> = l.range(s..e).map(|x| *x.0).collect();
    for x in old {
        l.remove(&x);
    }
}
/// The edition of the token at `q` if such a macro has written it.
pub fn edition(g: &G, mut q: u32) -> Option<&'static str> {
    if q < X0 || !ANY_EDITION.load(Relaxed) {
        return None;
    }
    let l = EDITIONS.read().unwrap_or_else(|e| e.into_inner());
    while q >= X0 {
        let w = g.sidew(q);
        if let Some((_, x)) = l.range(..=q).next_back() {
            if q < x.0 && (w == x.2 || w & CTX != 0) {
                return Some(x.1);
            }
        }
        q = g.writer(q);
    }
    None
}
/// Has `m` been called at `call`?
#[cold]
pub fn answered(m: &Macro, place: u64) -> bool {
    ANSWERS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .is_some_and(|l| l.contains_key(&(place, m.name, m.open)))
}
static ANSWERS: Mutex<Option<HashMap<Key, Arc<Made>>>> = Mutex::new(None);
fn held(l: &Slot) -> MutexGuard<'_, Option<Kid>> {
    l.lock().unwrap_or_else(|e| {
        let mut k = e.into_inner();
        if let Some(mut k) = k.take() {
            k.stop();
        }
        l.clear_poison();
        k
    })
}
fn late() -> String {
    format!("no answer from the macro within {} s", limit())
}
/// Seconds that a macro has.
fn limit() -> u32 {
    std::env::var("DERUST_MACRO_SECONDS")
        .ok()
        .and_then(|x| x.parse().ok())
        .filter(|x| *x > 0)
        .unwrap_or(60)
}
/// Do the programs of macros stay for the next build? Those that the first one starts are for a hundred crates, of
/// which few will change.
static STAY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn stay() {
    STAY.store(true, Relaxed);
}
/// A build is over, and another one may come.
pub fn rest() {
    if !STAY.load(Relaxed) {
        return end();
    }
    forget_calls();
}
/// The crate `name` of a project is done: its macros end.
pub fn end_of(name: &str, metadata: &str) {
    if STAY.load(Relaxed) {
        return;
    }
    let of = format!("\0{name}\0{metadata}");
    let done: Vec<_> = KIDS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .extract_if(.., |k| k.0.ends_with(&of))
        .collect();
    for k in done {
        if let Some(mut k) = held(&k.1).take() {
            k.stop();
        }
    }
}
/// No call is under way and none comes: ends all.
pub fn end() {
    for k in KIDS.lock().unwrap_or_else(|e| e.into_inner()).drain(..) {
        if let Some(mut k) = held(&k.1).take() {
            k.stop();
        }
    }
    forget_calls();
}
fn forget_calls() {
    *ANSWERS.lock().unwrap_or_else(|e| e.into_inner()) = None;
    MADE.write().unwrap_or_else(|e| e.into_inner()).clear();
    EDITIONS.write().unwrap_or_else(|e| e.into_inner()).clear();
}
/// What tells one version of a program from the next.
fn version(path: &str) -> (u64, i64, i64, u64) {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata(path).map_or((0, 0, 0, 0), |m| (m.ino(), m.mtime(), m.mtime_nsec(), m.len()))
}
struct Frame {
    kind: u32,
    new: usize,
    a: u32,
    b: u32,
    t: Vec<u32>,
    s: Vec<u32>,
}
impl Kid {
    /// `vars`: see there; empty for the crate that is compiled now, whose variables are those of this process.
    fn start(path: &str, name: &str, vars: &str) -> Result<Kid, String> {
        let path = if vars.is_empty() {
            path
        } else {
            &std::fs::canonicalize(path).map_or(path.into(), |p| p.to_string_lossy().into_owned())
        };
        let mut c = match host(path) {
            Some(h) => {
                let mut c = Command::new(h);
                c.arg(path);
                c
            }
            None => Command::new(if path.contains('/') {
                path.into()
            } else {
                format!("./{path}")
            }),
        };
        if !vars.is_empty() {
            with_vars(&mut c, vars);
        }
        let child = crate::util::start(c.stdin(Stdio::piped()).stdout(Stdio::piped()))
            .map_err(|e| format!("cannot start `{path}`: {e}"))?;
        const NOWAIT: i32 = if cfg!(target_os = "linux") { 0x800 } else { 4 };
        for f in [child.stdin.as_ref().unwrap().as_raw_fd(), child.stdout.as_ref().unwrap().as_raw_fd()] {
            unsafe {
                fcntl(f, 4, fcntl(f, 3) | NOWAIT);
            }
        }
        Ok(Kid {
            version: version(path),
            path: path.into(),
            child,
            name: name.into(),
            call: 0,
            texts: vec![],
            ours: HashMap::new(),
            sent: 0,
            end: Instant::now(),
        })
    }
    /// It is not asked: what it does there is of no use to anybody.
    fn stop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
    fn gone(&mut self) -> String {
        // Its output is closed. If it still runs, that is over now.
        let t = Instant::now();
        let s = loop {
            match self.child.try_wait() {
                Ok(None) if t.elapsed() < Duration::from_millis(200) => std::thread::sleep(Duration::from_millis(1)),
                Ok(Some(s)) => break Some(s),
                _ => break None,
            }
        };
        s.map_or("the program of the macro closed its output".into(), |s| {
            format!("the program of the macro ended without an answer ({s})")
        })
    }
    /// Waits until one of the pipes is ready; true: there is something to read.
    fn ready(&mut self, out: bool) -> Result<bool, String> {
        let (i, o) = (self.child.stdin.as_ref().unwrap().as_raw_fd(), self.child.stdout.as_ref().unwrap().as_raw_fd());
        loop {
            let left = self.end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(late());
            }
            let mut p = [Poll { fd: o, want: IN, got: 0 }, Poll { fd: i, want: OUT, got: 0 }];
            let n = unsafe { poll(p.as_mut_ptr(), 1 + out as Nfds, left.as_millis().clamp(1, 1 << 30) as i32) };
            if n < 0 && std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted {
                return Err("cannot wait for the macro".into());
            }
            if n > 0 {
                return Ok(p[0].got != 0);
            }
        }
    }
    fn send(&mut self, kind: u32, l: [&Coded; 2], args: [u32; 3]) -> Result<(), String> {
        let new = &self.texts[self.sent..];
        let bytes: usize = new.iter().map(|t| t.t.len()).sum();
        let n = [l[0].t.len(), l[1].t.len()];
        if bytes > MOST.0 as usize || n[0] + n[1] > MOST.1 as usize {
            return Err("this is too much for a macro".into());
        }
        let mut b: Vec<u8> = Vec::with_capacity(HEAD * 4 + new.len() * 4 + bytes + 4 + (n[0] + n[1]) * 8);
        for w in [
            MAGIC,
            kind,
            self.call,
            new.len() as u32,
            bytes as u32,
            n[0] as u32,
            n[1] as u32,
            args[0],
            args[1],
            args[2],
        ] {
            b.extend(w.to_ne_bytes());
        }
        for t in new {
            b.extend((t.t.len() as u32).to_ne_bytes());
        }
        for t in new {
            b.extend(t.t.as_bytes());
        }
        b.resize(b.len().next_multiple_of(4), 0);
        for w in l[0].t.iter().chain(&l[1].t).chain(&l[0].s).chain(&l[1].s) {
            b.extend(w.to_ne_bytes());
        }
        self.sent = self.texts.len();
        let f = self.child.stdin.as_ref().unwrap().as_raw_fd();
        let mut at = 0;
        while at < b.len() {
            let r = unsafe { write(f, b[at..].as_ptr().cast(), b.len() - at) };
            if r > 0 {
                at += r as usize;
                continue;
            }
            match std::io::Error::last_os_error().kind() {
                std::io::ErrorKind::Interrupted => {}
                std::io::ErrorKind::WouldBlock => {
                    if self.ready(true)? {
                        let mut x = [0];
                        return Err(if self.some(&mut x)? == 0 {
                            self.gone()
                        } else {
                            "the macro answered before it was asked".into()
                        });
                    }
                }
                _ => return Err(self.gone()),
            }
        }
        Ok(())
    }
    /// Reads what there is, at least a byte: how many. 0: it is closed.
    fn some(&mut self, b: &mut [u8]) -> Result<usize, String> {
        let f = self.child.stdout.as_ref().unwrap().as_raw_fd();
        loop {
            let r = unsafe { read(f, b.as_mut_ptr().cast(), b.len()) };
            if r >= 0 {
                return Ok(r as usize);
            }
            match std::io::Error::last_os_error().kind() {
                std::io::ErrorKind::Interrupted => {}
                std::io::ErrorKind::WouldBlock => {
                    self.ready(false)?;
                }
                _ => return Ok(0),
            }
        }
    }
    /// The next `n` bytes. Room is made as they come: the length may be a lie.
    fn bytes(&mut self, n: usize) -> Result<Vec<u8>, String> {
        let (mut b, mut at) = (vec![], 0);
        while at < n {
            if at == b.len() {
                b.resize(n.min((2 * at).max(1 << 16)), 0);
            }
            match self.some(&mut b[at..])? {
                0 => return Err(self.gone()),
                r => at += r,
            }
        }
        Ok(b)
    }
    fn receive(&mut self) -> Result<Frame, String> {
        let broken = |what: &str| Err(format!("the program of the macro sent something that is not an answer: {what}"));
        let h = words(&self.bytes(HEAD * 4)?);
        if h[0] != MAGIC {
            return broken("no frame");
        }
        if h[2] != self.call {
            return broken("wrong call");
        }
        if !matches!(h[1], F_DONE | F_PANIC | F_LEX | F_ASK) {
            return broken("unknown frame");
        }
        let (nt, size, n) = (h[3], h[4], h[5]);
        if nt > MOST.1 || size > MOST.0 || n > MOST.1 || h[6] != 0 {
            return broken("lengths");
        }
        let lens = words(&self.bytes(nt as usize * 4)?);
        if lens.iter().map(|x| *x as u64).sum::<u64>() != size as u64 {
            return broken("lengths of texts");
        }
        let b = self.bytes((size as usize).next_multiple_of(4))?;
        let (new, mut p) = (self.texts.len(), 0);
        for l in lens {
            let e = p + l as usize;
            let Ok(t) = std::str::from_utf8(&b[p..e]) else {
                return broken("a text that is not UTF-8");
            };
            self.texts.push(Text { t: t.into(), id: 0, lit: None });
            p = e;
        }
        // It knows its own.
        self.sent = self.texts.len();
        let t = words(&self.bytes(n as usize * 4)?);
        let s = words(&self.bytes(n as usize * 4)?);
        // Only for `SUBT`.
        SPENT[2].fetch_add(h[9] as u64, Relaxed);
        Ok(Frame { kind: h[1], new, a: h[7], b: h[8], t, s })
    }
    /// The number of the text `t`, which is `sym` with us.
    fn text(&mut self, sym: u32, id: u32, t: impl FnOnce() -> String) -> u32 {
        if let Some(i) = self.ours.get(&sym) {
            return *i;
        }
        let i = self.add(t(), id);
        self.ours.insert(sym, i);
        i
    }
    fn add(&mut self, t: String, id: u32) -> u32 {
        self.texts.push(Text { t, id, lit: None });
        self.texts.len() as u32 - 1
    }
}
fn words(b: &[u8]) -> Vec<u32> {
    b.chunks_exact(4).map(|w| u32::from_ne_bytes(w.try_into().unwrap())).collect()
}

// ---------------------------------------------------------------- tokens
/// Words and spans as they are in a frame.
#[derive(Default)]
struct Coded {
    t: Vec<u32>,
    s: Vec<u32>,
}
/// The tokens at the positions `l`; their spans count from `first`.
fn code(g: &G, k: &mut Kid, l: &[u32], first: u32) -> Coded {
    coded(
        k,
        l.len(),
        |i| (g.tok(l[i]), first + i as u32),
        |i| g.lit_str(l[i]),
        |i| g.spaced(l[i]),
        |i| g.was_before_sign(l[i]),
        |i| raw(g, l[i]),
        g,
    )
}
/// Is there an `r#` before the name at `q`, which is no keyword?
fn raw(g: &G, q: u32) -> bool {
    let r = if q < X0 { q } else { g.sidew(q) };
    r < X0
        && g.tok(r).payload() == g.tok(q).payload()
        && matches!(g.tok(r).kind(), k::IDENT | k::MACID)
        && g.src[g.offset(r)..].starts_with(b"r#")
}
/// The same for `n` tokens: `at` gives them with their spans, `text` those of literals, `apart` says whether something
/// is between token and the next, `before_sign` whether there was a sign directly behind the last one where that is
/// from.
fn coded(
    k: &mut Kid,
    n: usize,
    at: impl Fn(usize) -> (u32, u32),
    text: impl Fn(usize) -> String,
    apart: impl Fn(usize) -> bool,
    before_sign: impl Fn(usize) -> bool,
    raw: impl Fn(usize) -> bool,
    g: &G,
) -> Coded {
    let mut c = Coded { t: Vec::with_capacity(n + n / 8), s: Vec::with_capacity(n + n / 8) };
    let mut open: Vec<usize> = vec![];
    let mut i = 0;
    while i < n {
        let (t, s) = at(i);
        let near = i + 1 < n && !apart(i);
        let s = if near { s | CLOSE } else { s };
        let mut put = |w: u32| {
            c.t.push(w);
            c.s.push(s);
        };
        match t.kind() {
            k::IDENT | k::KW | k::MACID => {
                let y = t.payload();
                let raw = t.kind() != k::KW && (y < NKW && !old_name(g, y) || raw(i));
                put(if raw { W_RAW } else { W_IDENT }
                    | k.text(
                        y,
                        if t.kind() == k::KW {
                            t
                        } else if y < NKW {
                            kw(y)
                        } else {
                            tok(k::IDENT, y)
                        },
                        || {
                            if is_crate(g, t) {
                                "$crate".into()
                            } else {
                                g.name(y).into()
                            }
                        },
                    ) << 3);
            }
            k::LIFE => {
                let y = t.payload();
                put(W_JOINT | (b'\'' as u32) << 3);
                put(W_IDENT | k.text(y, if y < NKW { kw(y) } else { tok(k::IDENT, y) }, || g.name(y).into()) << 3);
            }
            k::INT..=k::BSTR => {
                let end = i + 1 < n && at(i + 1).0 == odd::SUFFIX;
                // Those with a symbol always have the same text.
                let x = if !end && matches!(t.kind(), k::STR | k::BSTR | k::FLOAT | k::INTBIG) {
                    k.text(t.payload(), 0, || text(i))
                } else {
                    let mut o = text(i);
                    if end {
                        i += 1;
                        o += &text(i);
                    }
                    k.add(o, 0)
                };
                put(W_LIT | x << 3);
            }
            k::LP..=k::LC | k::NTO => {
                open.push(c.t.len());
                c.t.push(W_OPEN | delim(t) << 3);
                c.s.push(s);
            }
            k::RP..=k::RC | k::NTC => {
                put(W_CLOSE | delim(t) << 3 | if t.kind() == k::NTC { (t.payload() + 1) << 5 } else { 0 });
                if let Some(o) = open.pop() {
                    c.t[o] |= ((c.t.len() - 1 - o) as u32) << 5;
                }
            }
            k::EOF => {}
            _ => {
                let p: &str = if t.kind() == k::ODD {
                    match t {
                        odd::DOLLAR => "$",
                        odd::QUEST => "?",
                        _ => "~",
                    }
                } else {
                    PTEXT[t.kind() as usize - k::LP as usize]
                };
                // In `<->` they are not `<` and `->`, and in `....` not `..` twice.
                let ends_sign =
                    i > 0 && matches!((at(i - 1).0, t), (k::LT, k::MINUS) | (k::DOT2, k::DOT)) && !apart(i - 1);
                let next = if i + 1 == n {
                    // As the only token of a `$a:tt` it keeps what it was in the call.
                    before_sign(i)
                } else {
                    let u = at(i + 1).0;
                    ((k::COMMA..=k::BANG).contains(&u.kind()) || u.kind() == k::ODD)
                        && near
                        && (ends_sign || !parted(p, u))
                };
                for (j, b) in p.bytes().enumerate() {
                    put(if j + 1 < p.len() || next { W_JOINT } else { W_ALONE } | (b as u32) << 3);
                }
            }
        }
        i += 1;
    }
    c
}
use crate::mac::PTEXT;
/// Would the operator `p` and the token `next` be other tokens if they were written together, as `:` and `::`? Then
/// whoever wrote them, or a macro that made them, kept them apart.
fn parted(p: &str, next: u32) -> bool {
    if next.kind() == k::ODD || p.len() == 3 {
        return false;
    }
    let l: Vec<u8> = p
        .bytes()
        .chain(PTEXT[next.kind() as usize - k::LP as usize].bytes())
        .take(3)
        .collect();
    glue(&l).is_some_and(|(_, n)| n > p.len())
}
fn delim(t: u32) -> u32 {
    match t.kind() {
        k::LP | k::RP => 0,
        k::LC | k::RC => 1,
        k::LB | k::RB => 2,
        _ => 3,
    }
}
/// Our token for the longest start of `l` that is one, and how many characters that has.
fn glue(l: &[u8]) -> Option<(u32, usize)> {
    for n in (1..=l.len().min(3)).rev() {
        if let Some(i) = PTEXT
            .iter()
            .enumerate()
            .skip((k::COMMA - k::LP) as usize)
            .find(|x| x.1.as_bytes() == &l[..n])
        {
            return Some((k::LP + i.0 as u32, n));
        }
    }
    Some((
        match l[0] {
            b'$' => odd::DOLLAR,
            b'?' => odd::QUEST,
            b'~' => odd::TILDE,
            _ => return None,
        },
        1,
    ))
}
/// Makes our tokens of what a macro sent for a call with `n` tokens. All of it is checked here.
fn decode(g: &G, k: &mut Kid, f: &Frame, a: &[u32], b: &[u32]) -> Result<Made, String> {
    let n = a.len() + b.len();
    let bad = |what: &str| Err(format!("the macro gave a wrong stream of tokens: {what}"));
    let mut o = Made { t: Vec::with_capacity(f.t.len() + 1), s: Vec::with_capacity(f.t.len() + 1) };
    // Where a bracket is, and what must close it: 3 for those that cannot be seen and count for nothing, as with rustc,
    // because a macro made them.
    let mut open: Vec<(usize, u32)> = vec![];
    let mut i = 0;
    let char = |i: usize| -> Option<u8> {
        f.t.get(i)
            .filter(|w| *w & 6 == W_ALONE)
            .map(|w| if w >> 3 < 128 { (w >> 3) as u8 } else { 0 })
    };
    while i < f.t.len() {
        let (w, s) = (f.t[i], Some(f.s[i] & !CLOSE).filter(|s| *s < SITES + n as u32).unwrap_or(0));
        let x = w >> 3;
        i += 1;
        let mut put = |t: u32| {
            o.t.push(t);
            o.s.push(s);
        };
        match w & 7 {
            W_IDENT | W_RAW => {
                let t = ident(g, k, x, w & 7 == W_RAW)?;
                // The text does not say whose `$crate` it is, but the place does.
                let t = if is_crate(g, t) && s >= SITES {
                    let i = (s - SITES) as usize;
                    let was = g.tok(if i < a.len() { a[i] } else { b[i - a.len()] });
                    if is_crate(g, was) {
                        was
                    } else {
                        t
                    }
                } else {
                    t
                };
                // `quote!` means its own crate.
                put(if s == 2 && t == kw(s::CRATE) {
                    g.crates
                        .iter()
                        .find(|c| c.name == "proc_macro" && c.metadata == "std")
                        .map_or(t, |c| kw(c.dollar))
                } else {
                    t
                })
            }
            W_LIT => {
                let Some(t) = k.texts.get_mut(x as usize) else {
                    return bad("a literal without text");
                };
                if t.lit.is_none() {
                    t.lit = Some(literal(g, &t.t)?);
                }
                let l = t.lit.as_ref().unwrap();
                for t in l {
                    put(*t);
                }
                if l.last() == Some(&odd::SUFFIX) {
                    if !suffixed(g, a, b, s, &t.t) {
                        return bad("a literal with a suffix of its own");
                    }
                    *o.s.last_mut().unwrap() += 1;
                }
            }
            W_OPEN => {
                let d = if x & 3 != 3 {
                    x & 3
                } else {
                    match f.t.get(i - 1 + (w >> 5) as usize) {
                        Some(c) if c & 31 == W_CLOSE | 3 << 3 && c >> 5 <= crate::mac::fr::VIS + 1 => c >> 3,
                        _ => return bad("brackets that do not match"),
                    }
                };
                open.push((o.t.len(), d));
                if d != 3 {
                    o.t.push(*[k::LP, k::LC, k::LB].get(d as usize).unwrap_or(&k::NTO));
                    o.s.push(s);
                }
            }
            W_CLOSE => {
                let Some((at, d)) = open.pop().filter(|p| p.1 == x) else {
                    return bad("brackets that do not match");
                };
                if d != 3 {
                    put(if d < 3 {
                        [k::RP, k::RC, k::RB][d as usize]
                    } else {
                        tok(k::NTC, (d >> 2) - 1)
                    });
                    let n = o.t.len() - 1 - at;
                    if n >= 1 << 26 {
                        return bad("too long");
                    }
                    o.t[at] |= (n as u32) << 6;
                }
            }
            W_ALONE | W_JOINT => {
                let c = char(i - 1).unwrap();
                if c == b'\'' {
                    let Some(y) = f.t.get(i).filter(|n| w & 7 == W_JOINT && *n & 7 <= W_RAW) else {
                        return bad("`'` without a name behind it");
                    };
                    let t = ident(g, k, y >> 3, false)?;
                    put(tok(k::LIFE, t.payload()));
                    i += 1;
                    continue;
                }
                let mut l = [c, 0, 0];
                let mut m = 1;
                while m < 3 && f.t[i + m - 2] & 7 == W_JOINT {
                    match char(i + m - 1) {
                        Some(c) if c != b'\'' => {
                            l[m] = c;
                            m += 1;
                        }
                        _ => break,
                    }
                }
                let Some((t, m)) = glue(&l[..m]) else {
                    return bad("an unknown character");
                };
                i += m - 1;
                // Our tokens have halves of these, see `G::glued`.
                let second = match l {
                    [b'<', b'-', _] if t == k::LT => Some(k::MINUS),
                    [b'.', b'.', b'.'] => Some(k::DOT),
                    _ => None,
                };
                if let Some(second) = second {
                    i += 1;
                    o.t.extend([t, second]);
                    o.s.extend([s, s | TOUCHES]);
                    continue;
                }
                // What the lexer calls an identifier before a `!`.
                if t == k::BANG {
                    if let Some(p) = o.t.last_mut() {
                        if *p & 63 == k::IDENT {
                            *p += k::MACID - k::IDENT;
                        }
                    }
                }
                o.t.push(t);
                o.s.push(s);
            }
            _ => return bad("an unknown kind of token"),
        }
    }
    if !open.is_empty() {
        return bad("a bracket that is not closed");
    }
    Ok(o)
}
/// Is token `t` the `$crate` of some crate?
pub fn is_crate(g: &G, t: u32) -> bool {
    t.kind() == k::KW && g.name(t.payload()).is_empty()
}
/// Is the keyword `y` a name like others in this crate?
fn old_name(g: &G, y: u32) -> bool {
    g.syms.e15 && matches!(y, s::ASYNC | s::AWAIT | s::TRY)
}
/// The token for text `x` as an identifier.
fn ident(g: &G, k: &mut Kid, x: u32, raw: bool) -> Result<u32, String> {
    let Some(t) = k.texts.get_mut(x as usize) else {
        return Err("the macro gave a wrong stream of tokens: a name without text".into());
    };
    if t.id == 0 {
        t.id = if t.t == "_" {
            kw(s::UNDERSCORE)
        } else {
            let y = g
                .new_name(&t.t)
                .ok_or_else(|| format!("the macro made `{}`, which is not a valid identifier", t.t))?;
            if y < NKW && !old_name(g, y) {
                kw(y)
            } else {
                tok(k::IDENT, y)
            }
        };
    }
    if raw && t.id & 63 == k::KW {
        if matches!(t.id >> 6, s::CRATE | s::SELF | s::SUPER | s::SELFTY | s::UNDERSCORE) || t.id >> 6 >= NKW {
            return Err(format!("`{}` cannot be a raw identifier", t.t));
        }
        return Ok(tok(k::IDENT, t.id >> 6));
    }
    Ok(t.id)
}
/// Is `t` the literal that the call has at `s`, with its suffix behind it? That is read where it was written.
#[cold]
fn suffixed(g: &G, a: &[u32], b: &[u32], s: u32, t: &str) -> bool {
    let at = |i: usize| a.get(i).or_else(|| b.get(i - a.len())).copied();
    let Some(i) = s.checked_sub(SITES) else { return false };
    let (Some(x), Some(y)) = (at(i as usize), at(i as usize + 1)) else {
        return false;
    };
    g.tok(y) == odd::SUFFIX && g.lit_str(x) + &g.lit_str(y) == t
}
/// The tokens of a literal, with a `-` in front of it.
fn literal(g: &G, t: &str) -> Result<Vec<u32>, String> {
    let wrong = || format!("the macro made `{t}`, which is not a valid literal");
    let l = lexed(g, t, "").map_err(|_| wrong())?.0;
    let n = (l.first() == Some(&k::MINUS)) as usize;
    let lit = |t: u32| {
        if n == 1 {
            matches!(t.kind(), k::INT | k::INTBIG | k::FLOAT)
        } else {
            matches!(t.kind(), k::INT..=k::BSTR)
        }
    };
    let end = n + 1 + (l.last() == Some(&odd::SUFFIX)) as usize;
    if l.len() != end || !lit(l[n]) || !t.is_ascii() && t.starts_with(char::is_whitespace) || t.trim() != t {
        return Err(wrong());
    }
    Ok(l)
}
/// Tokens of a text in a crate of this edition, and where each starts in the source; or why it has none.
fn lexed(g: &G, t: &str, edition: &str) -> Result<(Vec<u32>, Vec<u32>), String> {
    // Nobody writes behind it, where the lexer may look.
    let at = g.new_room(t);
    let (mut b, mut pos) = (vec![0; 2 * t.len() + 130], vec![]);
    let mut loose = Loose {
        strict: (!edition.is_empty()).then_some(edition >= "2021"),
        docs: true,
        ..Default::default()
    };
    let n = lex(
        &g.src[..(at + t.len() + 128).min(g.src.len())],
        at,
        at + t.len(),
        &mut b,
        &g.syms,
        Some(&mut pos),
        Some(&mut loose),
    )
    .map_err(|e| {
        if e.1 == UNMATCHED {
            format!("unexpected closing delimiter: `{}`", g.src[e.0] as char)
        } else {
            e.1.into()
        }
    })?;
    b.truncate(n);
    let guarded = |i: usize| b[i] == k::HASH && matches!(g.src[pos[i] as usize + 1], b'"' | b'#');
    if edition >= "2024" && (0..n).any(guarded) {
        return Err("invalid string literal: reserved since edition 2024".into());
    }
    if !loose.close.is_empty() {
        return Err("unexpected closing delimiter: `}`".into());
    }
    if !loose.open.is_empty() {
        return Err("this file contains an unclosed delimiter".into());
    }
    Ok((b, pos))
}

// ---------------------------------------------------------------- calls
/// Calls, microseconds until their answers were here, and those of them in the macros themselves.
pub static SPENT: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
/// What `m`, called at `call`, makes of the tokens at the positions `a` (arguments of an attribute) and `b`.
/// `place`: see `X::place`; `first`: this is the walk that makes the calls.
pub fn call(g: &G, m: &Macro, call: u32, a: &[u32], b: &[u32], place: u64, first: bool) -> Arc<Made> {
    let key = (place, m.name, m.open);
    if let Some(r) = ANSWERS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .and_then(|l| l.get(&key))
    {
        return r.clone();
    }
    // A body of a library that is read again here asks again: it may have been left out of what the library was
    // compiled to.
    let again = crate::image::away() != 0;
    if !first && !again {
        fail(call, format!("unsupported: a call of the foreign macro `{}` here", g.name(m.name)));
    }
    let (kind, what) = match m.native {
        Native::Derive => (0, "proc-macro derive"),
        Native::Attribute => (1, "custom attribute"),
        _ => (2, "proc macro"),
    };
    if SPENT[0].load(Relaxed) > 4 {
        g.offsets(g.srcpos(call));
    }
    let path = parts(g, m)[0];
    let name = g.name(m.name);
    // A library that is compiled again for a row, or whose body is read here, was compiled with other variables.
    let (own, me) = (g.crates.last().unwrap(), g.crate_at(call));
    let (vars, whose) = if g.win.no == 0 && g.given.is_none() && std::ptr::eq(own, me) {
        ("", String::new())
    } else {
        (&me.vars[..], format!("{path}\0{}\0{}", me.name, me.metadata))
    };
    let kid = if vars.is_empty() { path } else { &whose };
    let slot = {
        let mut l = KIDS.lock().unwrap_or_else(|e| e.into_inner());
        match l.iter().find(|x| x.0 == kid) {
            Some(x) => x.1.clone(),
            None => {
                let s = Slot::default();
                l.push((kid.into(), s.clone()));
                s
            }
        }
    };
    let mut held = held(&slot);
    // It may have been built again since it was started.
    if STAY.load(Relaxed) && held.as_ref().is_some_and(|k| k.version != version(&k.path)) {
        held.take().unwrap().stop();
    }
    if held.is_none() {
        *held = Some(
            locate(path)
                .ok_or_else(|| format!("the crate of the macro `{name}` is missing: `{path}`"))
                .and_then(|p| Kid::start(&p, name, vars))
                .unwrap_or_else(|e| fail(call, e)),
        );
    }
    let slow = SLOW.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|x| x == path);
    let k = held.as_mut().unwrap();
    k.name = name.into();
    let start = Instant::now();
    let r = if slow {
        Err(late())
    } else {
        ask(g, k, m, call, kind, a, b)
    };
    if !again {
        SPENT[0].fetch_add(1, Relaxed);
    }
    SPENT[1].fetch_add(start.elapsed().as_micros() as u64, Relaxed);
    match r {
        Ok(r) => {
            let r = Arc::new(r);
            ANSWERS
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .get_or_insert_default()
                .insert(key, r.clone());
            r
        }
        Err(e) => {
            if Instant::now() >= held.as_ref().unwrap().end && e == late() {
                SLOW.lock().unwrap_or_else(|e| e.into_inner()).push(path.into());
            }
            let mut k = held.take().unwrap();
            k.stop();
            drop(held);
            fail(call, format!("{what} `{name}`: {e}"))
        }
    }
}
fn ask(g: &G, k: &mut Kid, m: &Macro, call: u32, kind: u32, a: &[u32], b: &[u32]) -> Result<Made, String> {
    let (x, y) = (code(g, k, a, SITES), code(g, k, b, SITES + a.len() as u32));
    let l = limit();
    k.end = Instant::now() + Duration::from_secs(l as u64);
    k.call = k.call.wrapping_add(1);
    let name = k.name.clone();
    let i = k.text(m.name, 0, || name);
    k.send(
        F_CALL,
        [&x, &y],
        [
            i,
            kind | (if crate::image::away() != 0 {
                0
            } else {
                SPENT[0].load(Relaxed) as u32
            }) << 2,
            l.saturating_add(5),
        ],
    )?;
    loop {
        let f = k.receive()?;
        let new = |k: &Kid| k.texts.get(f.new).map_or(String::new(), |t| t.t.clone());
        match f.kind {
            F_DONE => {
                return decode(g, k, &f, a, b);
            }
            F_PANIC => {
                let t = new(k);
                return Err(if t.is_empty() {
                    "it panicked".into()
                } else {
                    format!("it panicked: {t}")
                });
            }
            F_LEX => {
                // The text that was sent last.
                let t = k
                    .texts
                    .get(f.new..)
                    .and_then(|l| l.last())
                    .map_or(String::new(), |t| t.t.clone());
                match lexed(g, &t, parts(g, m)[2]) {
                    Err(e) => {
                        k.add(e, 0);
                        k.send(F_LEXED, [&Coded::default(), &Coded::default()], [0; 3])?
                    }
                    Ok((l, pos)) => {
                        let src = |i: usize| &g.src[pos[i] as usize..];
                        let text = |i: usize| g.lit_at(l[i], Some(src(i)));
                        let apart = |i: usize| pos[i] as usize + g.len_at(l[i], src(i)) != pos[i + 1] as usize;
                        let c =
                            coded(k, l.len(), |i| (l[i], 0), text, apart, |_| false, |i| src(i).starts_with(b"r#"), g);
                        k.send(F_LEXED, [&c, &Coded::default()], [1, 0, 0])?
                    }
                }
            }
            _ => {
                let of = |s: u32| match s & !WHOLE {
                    x if x < SITES || x >= SITES + (a.len() + b.len()) as u32 => call,
                    x => {
                        let i = (x - SITES) as usize;
                        if i < a.len() {
                            a[i]
                        } else {
                            b[i - a.len()]
                        }
                    }
                };
                // What a macro has made is where the whole call of that macro is.
                let ends = |s: u32| {
                    let (q, whole) = (of(s), s & !WHOLE < SITES);
                    let p = g.srcpos(q);
                    let mut n = p;
                    while g.tok(n).kind() != k::MACID && g.tok(n + 1) == k::PATH || g.tok(n) == k::PATH {
                        n += 1;
                    }
                    if (whole || g.tok(q) != g.tok(p))
                        && g.tok(n).kind() == k::MACID
                        && g.tok(n + 1) == k::BANG
                        && crate::mac::opens(g.tok(n + 2))
                    {
                        (crate::mac::call_start(g, n), n + 2, true)
                    } else {
                        (p, p, s & WHOLE != 0)
                    }
                };
                let ((p, ..), (_, last, whole)) = (ends(f.a), ends(f.b));
                match g.cut(p) {
                    None => k.send(F_PLACE, [&Coded::default(), &Coded::default()], [0; 3])?,
                    Some(c) => {
                        let (at, t) = (g.offset(p), g.tok(last));
                        let e = if whole && crate::mac::opens(t) {
                            g.offset(last + t.payload()) + 1
                        } else {
                            g.offset(last) + g.raw_len(last)
                        };
                        let e = e.min(c.file.e).max(at);
                        k.add(c.file.path.to_string(), 0);
                        k.add(String::from_utf8_lossy(&g.src[at..e]).into(), 0);
                        let ((l0, c0), (l1, c1)) = (g.line(c.file, at), g.line(c.file, e));
                        let w = [l0, c0, l1, c1, at - c.file.s, e - c.file.s].map(|x| x as u32).to_vec();
                        k.send(F_PLACE, [&Coded { s: w.clone(), t: w }, &Coded::default()], [1, 0, 0])?
                    }
                }
            }
        }
    }
}
/// The side word of each token of an answer, for `X::foreign`: from where it is in the call, or what `site` says.
/// With `TOUCHES` that is said of the token, too.
pub fn side(g: &G, call: u32, own: u32, a: &[u32], b: &[u32], s: u32) -> u32 {
    let at = |q: u32| if q < X0 { q } else { g.sidew(q) };
    let (touches, s) = (s & TOUCHES, s & !TOUCHES);
    let side = match s {
        0 => at(call),
        1 | 2 => CTX | own,
        _ => {
            let i = (s - SITES) as usize;
            at(if i < a.len() { a[i] } else { b[i - a.len()] })
        }
    };
    side | touches
}
use std::sync::atomic::Ordering::Relaxed;
