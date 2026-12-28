//! Source files: finds, reads, lexes and walks them. Design: docs/design/crates.md, "Files".
//!  Text of files and tokens lie in one space each (`X0`). A file is lexed in one go or, if it is large, in chunks;
//! each such stretch is a `Cut`, which knows where its text and where its tokens start. The root file comes first. What
//! its `mod x;` name is read by threads that share a
//! queue: whoever has walked a file queues what that names. `join` then puts all chunks in the order they would have if
//! each file stood in the place of its `mod x;`, so numbers and messages depend neither on the schedule nor on what is
//! in which file.
use crate::{
    collect::{self, Chunk, Kid},
    glob::*,
    lex::{self, k, kw, s, LexErr},
    mac,
    par::{self, par},
    util::{huge_pages, soon_used, will_fill, Phase, MUCH},
};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{
    atomic::{AtomicU32, AtomicUsize, Ordering::*},
    Mutex, OnceLock,
};

/// Tokens of files and of `PRELUDE` lie below this position; behind it what macros make.
pub const X0: u32 = 1 << 28;
/// The same for text: literals that macros make lie behind this offset. There are some three to five bytes for a token,
/// and only positions of tokens have to fit in 28 bits.
pub const MADE: usize = 1 << 29;
/// The end of the room for tokens of files.
pub const TOKS: usize = X0 as usize - mac::PTOKS;
/// The rank of the file with the runtime of a target.
pub const RUNTIME: u32 = u32::MAX - 1;
/// NUL bytes behind each file, see `lex`.
pub const PAD: usize = 256;
/// More than there are chunks in a file: the tokens of each start one further from its bytes than those of the one
/// before.
pub const GAPS: usize = 1024;
/// What a thread takes of text and of token space at a time, and in a large crate, where that pays for huge pages.
const PIECE: usize = 256 << 10;
const BIG: usize = 2 << 20;
const SMALL: usize = 16 << 10;
/// Files within files, as deep as they may be.
const DEEP: u32 = 256;

/// Before the names of what is no source: see `G::asset`.
pub const TEXT: &str = "<text>";
pub const ENV: &str = "<env>";
pub const UNSET: &str = "<unset>";
thread_local! {
    /// Names of assets that were only found to be needed when it was too late, once a go is given up.
    pub static WANTED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(vec![]) };
}
/// A source file. Text `s..e`, without a BOM; `dir`, `rel`: where the files of its modules are, see `inner_dir`.
pub struct File {
    pub path: &'static str,
    pub s: usize,
    pub e: usize,
    dir: String,
    rel: u32,
    pub up: Option<&'static File>,
    deep: u32,
    // where `mod x;` names it, or 0
    pub at: u32,
    // place in the order of the source
    pub rank: AtomicU32,
    lines: OnceLock<Vec<u32>>,
    // `include!`d into this module, or `NONE`
    inc: u32,
    /// Where the `include!` is, or 0.
    pub by: u32,
}
impl File {
    /// Does it hold items? Not one that an `include!` in a body puts there.
    pub fn items(&self) -> bool {
        self.at != 0 || self.inc != NONE || self.by == 0
    }
}
/// Text `s..e` of `file` became the `n` tokens from `base` on. `offs`: their offsets, on demand.
pub struct Cut {
    pub s: usize,
    pub e: usize,
    pub base: u32,
    pub n: u32,
    pub file: &'static File,
    /// Where its tokens are, if that had to be found out in one go.
    pub offs: OnceLock<Vec<u32>>,
    /// How many lines end before each `LINES` bytes of it, and in all of it.
    lines: OnceLock<Vec<u32>>,
    /// The number of its first line.
    line: OnceLock<u32>,
}
/// The files and cuts of a crate as its image has them: few programs look at more than some of the thousand. `files`:
/// place of the path in `paths` << 32 | its length, text from .. to, rank; `cuts`: text from .. to, first token,
/// number, file.
#[derive(Clone, Copy)]
pub struct Lib {
    pub paths: &'static [u8],
    pub files: &'static [[u64; 4]],
    pub cuts: &'static [[u64; 5]],
}
impl Lib {
    pub fn path(&self, i: usize) -> &'static str {
        let p = self.files[i][0];
        std::str::from_utf8(&self.paths[(p >> 32) as usize..][..p as u32 as usize]).unwrap()
    }
}
/// The same with those that somebody has asked for: addresses, or 0.
pub struct Libs {
    l: Lib,
    files: Vec<AtomicUsize>,
    cuts: Vec<AtomicUsize>,
}
impl Libs {
    /// With one more stretch, behind all others.
    pub fn and(&self, c: &'static Cut) -> Libs {
        let (f, mut files, mut cuts) = (c.file, self.l.files.to_vec(), self.l.cuts.to_vec());
        let mut paths = self.l.paths.to_vec();
        let path = (paths.len() as u64) << 32 | f.path.len() as u64;
        paths.extend(f.path.as_bytes());
        files.push([path, f.s as u64, f.e as u64, f.rank.load(Relaxed) as u64]);
        cuts.push([c.s as u64, c.e as u64, c.base as u64, c.n as u64, files.len() as u64 - 1]);
        Libs::new(Lib { paths: paths.leak(), files: files.leak(), cuts: cuts.leak() })
    }
    pub fn new(l: Lib) -> Libs {
        // Memory that is 0 already is not written.
        let none = |n: usize| {
            let mut v = std::mem::ManuallyDrop::new(vec![0usize; n]);
            unsafe { Vec::from_raw_parts(v.as_mut_ptr() as *mut AtomicUsize, n, v.capacity()) }
        };
        Libs { l, files: none(l.files.len()), cuts: none(l.cuts.len()) }
    }
    /// The first thread to be done is right: then all have the same.
    fn once<T>(at: &AtomicUsize, f: impl FnOnce() -> T) -> &'static T {
        let mut p = at.load(Acquire);
        if p == 0 {
            let new = Box::into_raw(Box::new(f()));
            p = match at.compare_exchange(0, new as usize, AcqRel, Acquire) {
                Ok(_) => new as usize,
                Err(p) => {
                    drop(unsafe { Box::from_raw(new) });
                    p
                }
            };
        }
        unsafe { &*(p as *const T) }
    }
    /// Its first token.
    pub fn first(&self) -> u32 {
        self.l.cuts[0][2] as u32
    }
    fn file(&self, i: usize) -> &'static File {
        Self::once(&self.files[i], || {
            let f = self.l.files[i];
            File::old(self.l.path(i), f[1] as usize, f[2] as usize, f[3] as u32)
        })
    }
    fn cut(&self, i: usize) -> &'static Cut {
        Self::once(&self.cuts[i], || {
            let c = self.l.cuts[i];
            Cut::new(c[0] as usize, c[1] as usize, c[2] as u32, c[3] as u32, self.file(c[4] as usize))
        })
    }
    fn all(&self) -> impl Iterator<Item = &'static Cut> + '_ {
        (0..self.cuts.len()).map(|i| self.cut(i))
    }
}
// Looking for a place should not read more of the source than it must: that is no longer in the cache.
const LINES: usize = 128;
/// Where the files of a module are, if not simply in a directory below that of the module around it: that of a file, or
/// `#[path]` on `mod x {..}`.
#[derive(Clone, Copy)]
enum Dir {
    File(&'static File),
    Path(u32),
}
pub struct Files {
    /// End of the text and of the token space taken.
    text: AtomicUsize,
    toks: AtomicUsize,
    /// Those of images, in order.
    pub old: Phase<Vec<crate::shared::One<Libs>>>,
    /// See `WANTED`.
    pub wanted: Mutex<Vec<String>>,
    /// The same of the other crates of a project, `old` has only those of the library.
    pub others: Phase<Vec<crate::shared::One<Libs>>>,
    /// Those of this crate, sorted by `base`. `late`: of files that macros name.
    pub cuts: Phase<Vec<&'static Cut>>,
    pub late: Mutex<Vec<&'static Cut>>,
    /// Where the files go that macros name, one after the other.
    room: Mutex<Room>,
    dirs: Mutex<HashMap<u32, Dir>>,
    /// Modules whose files a macro named, for `order`, which takes them from here.
    pub named: Mutex<Vec<(u32, &'static Cut)>>,
    /// By the place of the name: module, first token and end.
    pub placed: Mutex<HashMap<u64, (u32, u32, u32)>>,
    /// Those found there again in this round.
    pub reused: Mutex<Vec<(u32, u32)>>,
    /// Are bodies read by now? What earlier goes found.
    fixed: std::sync::atomic::AtomicBool,
    /// An image is made, which must have all files that bodies ask for.
    pub kept: Phase<bool>,
    pub known: Phase<Vec<String>>,
    /// Once this much text is taken, the crate is a large one.
    large: Phase<usize>,
}

/// Is this an image that all programs read? As few pieces as can be, since each is a mapping of its own: so one thread
/// takes them all.
fn lone(g: &G) -> bool {
    g.old.making || crate::inside()
}

/// A thread's own piece of text and token space.
#[derive(Default)]
struct Room {
    s: usize,
    e: usize,
    t: usize,
    te: usize,
}
impl Room {
    fn new(g: &G, n: usize) -> Room {
        let mut r = Room::default();
        r.text(g, n);
        r.toks(g, n);
        r
    }
    /// `n` more, from a multiple of `n` on if that is `BIG`.
    fn take(a: &AtomicUsize, n: usize, end: usize) -> usize {
        let at = |s: usize| if n == BIG { s.next_multiple_of(n) } else { s };
        let s = at(a.try_update(Relaxed, Relaxed, |s| Some(at(s) + n)).unwrap());
        if s + n > end {
            fail(0, "too much source text");
        }
        s
    }
    /// An image that all programs read gets no more than it needs, since each gap in it is one mapping more. When much
    /// of the space is taken, by a hundred dependencies say, pieces are small: what is left of the last one of each
    /// thread is lost.
    fn piece(g: &G, n: usize) -> usize {
        if g.win.no != 0 {
            return n.max(64 << 10).next_multiple_of(4096);
        }
        let taken = g.files.text.load(Relaxed);
        let least = if taken > *g.files.large && taken < X0 as usize / 2 {
            BIG
        } else if taken > X0 as usize / 4 {
            SMALL
        } else {
            PIECE
        };
        if lone(g) || n > least {
            n.next_multiple_of(4096)
        } else {
            least
        }
    }
    fn text(&mut self, g: &G, n: usize) {
        let n = Room::piece(g, n);
        let s = if g.win.no != 0 {
            crate::shared::take_text(n)
        } else {
            Room::take(&g.files.text, n, MADE)
        };
        // If nobody else took any since, the rest of the last piece is not lost.
        if s != self.e {
            self.s = s;
        }
        self.e = s + n;
        if n == BIG {
            will_fill(unsafe { g.src.as_ptr().add(s) } as *mut u8, n);
        }
    }
    fn toks(&mut self, g: &G, n: usize) {
        let n = Room::piece(g, n);
        let t = if g.win.no != 0 {
            crate::shared::take_tokens(g.win.no, n)
        } else {
            Room::take(&g.files.toks, n, TOKS)
        };
        if t != self.te {
            self.t = t;
        }
        self.te = t + n;
        if n == BIG {
            will_fill(unsafe { g.toks.add(t) } as *mut u8, n * 4);
        }
    }
}

/// Without a BOM, and where the tokens start: after a first line `#!..`, unless that is an attribute.
fn head(g: &G, s: usize, e: usize) -> (usize, usize) {
    let t = &g.src[..e + PAD];
    let s = s + 3 * t[s..].starts_with(b"\xef\xbb\xbf") as usize;
    if !t[s..].starts_with(b"#!") {
        return (s, s);
    }
    let mut p = s + 2;
    loop {
        if t[p].is_ascii_whitespace() {
            p += 1;
        }
        // One that documents something is a token.
        else if matches!(&t[p..p + 3], b"//!" | b"/*!")
            || matches!(&t[p..p + 3], b"///" | b"/**") && !matches!(t[p + 3], b'/' | b'*')
        {
            break;
        } else if t[p..].starts_with(b"//") {
            while p < e && t[p] != b'\n' {
                p += 1;
            }
        } else if t[p..].starts_with(b"/*") {
            let mut d = 0;
            loop {
                if p >= e {
                    break;
                }
                if t[p..].starts_with(b"/*") {
                    d += 1;
                    p += 2;
                } else if t[p..].starts_with(b"*/") {
                    d -= 1;
                    p += 2;
                    if d == 0 {
                        break;
                    }
                } else {
                    p += 1;
                }
            }
        } else {
            break;
        }
    }
    if t[p] == b'[' {
        return (s, s);
    }
    (s, t[s..e].iter().position(|c| *c == b'\n').map_or(e, |n| s + n))
}
fn sym_text(g: &G, x: u32) -> String {
    String::from_utf8_lossy(&lex::str_bytes(g.lit(x), 0)).into()
}
fn join(dir: &str, x: &str) -> String {
    Path::new(dir).join(x).to_string_lossy().into()
}
fn dir_of(path: &str) -> String {
    Path::new(path).parent().map_or(String::new(), |p| p.to_string_lossy().into())
}
/// Where the files of a module are: in the directory `.0`, or below it in one with the name `.1` if that is not 0 (that
/// of a module in `x.rs`).
type Place = (String, u32);
/// The same for a module `name {..}` in such a one. `path`: symbol of its `#[path]`, or `NONE`.
const IN_BLOCK: &str = "cannot declare a file module inside a block unless it has a path attribute";
fn inner_dir(g: &G, (dir, rel): Place, name: u32, path: u32) -> Place {
    if path != NONE {
        return (join(&dir, &sym_text(g, path)), 0);
    }
    let dir = if rel != 0 { join(&dir, g.name(rel)) } else { dir };
    (join(&dir, g.name(name)), 0)
}

/// A file to read: that of the module `name`, declared at `tok` in `up`.
/// Where text comes from: the file system, or an image (`G::given`).
enum From {
    File(std::fs::File),
    Text(&'static [u8]),
}
impl From {
    fn open(g: &G, p: &str) -> std::io::Result<From> {
        match &g.given {
            None => match crate::realstd::patched(p) {
                None => std::fs::File::open(crate::project::real(g.env, p)).map(From::File),
                Some(t) => t.map(From::Text),
            },
            Some(l) => l.get(p).map(|t| From::Text(t)).ok_or(std::io::ErrorKind::NotFound.into()),
        }
    }
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        use std::io::Read;
        match self {
            From::File(f) => f.read(b),
            From::Text(t) => t.read(b),
        }
    }
    fn len(&self) -> usize {
        match self {
            From::File(f) => f.metadata().map_or(0, |m| m.len() as usize),
            From::Text(t) => t.len(),
        }
    }
}
struct Task {
    id: usize,
    tok: u32,
    name: u32,
    path: u32,
    at: Place,
    up: &'static File,
}
/// Opens the file of a module. Also returns the path, and its `rel`.
fn open(g: &G, t: &Task) -> (From, String, u32) {
    let miss = |p: &str, e: std::io::Error| -> ! { fail(t.tok, format!("couldn't read `{p}`: {e}")) };
    if t.path != NONE {
        let p = join(&t.at.0, &sym_text(g, t.path));
        return match From::open(g, &p) {
            Ok(f) => (f, p, 0),
            Err(e) => miss(&p, e),
        };
    }
    let dir = if t.at.1 != 0 {
        join(&t.at.0, g.name(t.at.1))
    } else {
        t.at.0.clone()
    };
    let name = g.name(t.name);
    let (a, b) = (join(&dir, &format!("{name}.rs")), join(&dir, &format!("{name}/mod.rs")));
    match From::open(g, &a) {
        Ok(f) => {
            if g.given.is_none() && crate::project::real(g.env, &b).exists() {
                fail(t.tok, format!("file for module `{name}` found at both \"{a}\" and \"{b}\""));
            }
            (f, a, t.name)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => match From::open(g, &b) {
            Ok(f) => (f, b, 0),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                fail(t.tok, format!("file not found for module `{name}`: neither \"{a}\" nor \"{b}\""))
            }
            Err(e) => miss(&b, e),
        },
        Err(e) => miss(&a, e),
    }
}
/// The file at `path` is among those around `t`.
#[cold]
fn circular(t: &Task, path: &str) -> ! {
    let mut way = vec![path.to_string()];
    let mut u = Some(t.up);
    while let Some(x) = u {
        way.push(x.path.to_string());
        if Path::new(&x.path) == Path::new(path) {
            break;
        }
        u = x.up;
    }
    way.reverse();
    fail(t.tok, format!("circular modules: {}", way.join(" -> ")))
}
/// Reads the file of a module into `room`. Also returns where its tokens start.
fn read(g: &G, t: &Task, room: &mut Room) -> (&'static File, usize) {
    let (mut f, path, rel) = open(g, t);
    let mut u = Some(t.up);
    while let Some(x) = u {
        if Path::new(&x.path) == Path::new(&path) {
            circular(t, &path);
        }
        u = x.up;
    }
    if t.up.deep >= DEEP {
        fail(t.tok, "modules in files are nested too deeply");
    }
    let (at, e) = fill(g, &mut f, room).unwrap_or_else(|e| fail(t.tok, format!("couldn't read `{path}`: {e}")));
    let (s, p) = head(g, at, e);
    let dir = dir_of(&path);
    (
        Box::leak(Box::new(File {
            path: path.leak(),
            s,
            e,
            dir,
            rel,
            up: Some(t.up),
            deep: t.up.deep + 1,
            at: t.tok,
            rank: u32::MAX.into(),
            lines: OnceLock::new(),
            inc: NONE,
            by: 0,
        })),
        p,
    )
}
/// Reads all of `f` into `room`; returns where it is.
fn fill(g: &G, f: &mut From, room: &mut Room) -> std::io::Result<(usize, usize)> {
    if room.e - room.s < 4096 + PAD {
        room.text(g, 4096 + PAD);
    }
    let mut n = 0;
    loop {
        let cap = room.e - PAD - room.s;
        // Nobody else reads or writes here.
        let r =
            f.read(unsafe { std::slice::from_raw_parts_mut((g.src.as_ptr() as *mut u8).add(room.s + n), cap - n) })?;
        n += r;
        if r == 0 || n < cap {
            break;
        }
        let size = f.len().max(2 * n);
        let old = room.s;
        room.text(g, size + PAD + 1);
        unsafe {
            std::ptr::copy(g.src.as_ptr().add(old), (g.src.as_ptr() as *mut u8).add(room.s), n);
        }
    }
    let (at, e) = (room.s, room.s + n);
    if crate::project::stays() && n != 0 {
        if let Some(old) = known(g, &g.src[at..e]) {
            // What comes next has to find zeros behind it.
            unsafe { std::ptr::write_bytes((g.src.as_ptr() as *mut u8).add(at), 0, n) };
            return Ok((old, old + n));
        }
        learn(&g.src[at..e], at);
    }
    room.s = (e + PAD).min(room.e);
    Ok((at, e))
}
/// In a process that stays: where each text is that was ever read, by a hash. A crate is read again and again, mostly
/// with the same files, and no text is given back, as symbols lie in it.
static TEXTS: Mutex<std::collections::BTreeMap<u64, (usize, usize)>> = Mutex::new(std::collections::BTreeMap::new());
fn hash_of(t: &[u8]) -> u64 {
    let (l, rest) = t.as_chunks::<8>();
    let mix = |h: u64, x: u64| (h.rotate_left(23) ^ x).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let h = l.iter().fold(t.len() as u64, |h, x| mix(h, u64::from_le_bytes(*x)));
    rest.iter().fold(h, |h, x| mix(h, *x as u64))
}
/// Where `t` already is.
pub fn known(g: &G, t: &[u8]) -> Option<usize> {
    let (s, n) = *TEXTS.lock().unwrap().get(&hash_of(t))?;
    (g.src[s..s + n] == *t).then_some(s)
}
/// `t` is at `s`, for good.
pub fn learn(t: &[u8], s: usize) {
    TEXTS.lock().unwrap().insert(hash_of(t), (s, t.len()));
}
/// Lexes a file in one go into `room`.
fn lex_whole(g: &G, file: &'static File, p: usize, room: &mut Room) -> Result<&'static Cut, CompileError> {
    if room.te - room.t < file.e - p + 2 {
        room.toks(g, file.e - p + 2);
    }
    let base = room.t;
    let n = lex::lex(&g.src[..file.e + PAD], p, file.e, unsafe { (g.toks as *mut u32).add(base) }, &g.syms, None, None)
        .and_then(|n| text(g, p, file.e).map(|_| n))
        .map_err(|e| lex_err(g, file, p, e))?;
    room.t += n + 1;
    Ok(Box::leak(Box::new(Cut::new(p, file.e, base as u32, n as u32, file))))
}
/// Text must be UTF-8, and a CR must be before a LF. The lexer sees that only outside of comments and literals, the CR
/// also not in documentation.
fn text(g: &G, s: usize, e: usize) -> Result<(), LexErr> {
    let t = &g.src[s..e];
    let (mut cr, mut bad, mut i) = (0, false, 0);
    while i < t.len() {
        let mut j = (i + 4096).min(t.len());
        // Not within a character.
        while j < t.len() && t[j] & 0xc0 == 0x80 {
            j += 1;
        }
        let (a, b) = t[i..j].iter().fold((0, 0), |(a, b), c| (a | c, b | (*c == b'\r') as u8));
        cr |= b;
        // Few places have any other character.
        if a >= 128 {
            if std::str::from_utf8(&t[i..j]).is_err() {
                bad = true;
                break;
            }
            if has_turn(&t[i..j]) {
                TURNED.store(true, Relaxed);
            }
        }
        i = j;
    }
    if (cr != 0 || bad) && t.windows(2).any(|w| w[0] == b'\r' && w[1] != b'\n') {
        let mut buf: Vec<u32> = Vec::with_capacity(e - s + 130);
        if let Err(x) = lex::lex(
            &g.src[..e + PAD],
            s,
            e,
            buf.as_mut_ptr(),
            &g.syms,
            Some(&mut vec![]),
            Some(&mut Default::default()),
        ) {
            if x.1.starts_with("bare CR") {
                return Err(x);
            }
        }
    }
    if !bad {
        return Ok(());
    }
    std::str::from_utf8(t)
        .map(|_| ())
        .map_err(|x| LexErr(s + x.valid_up_to(), "the file is not valid UTF-8"))
}
/// Is there a character in some file that changes the direction of the text around it, so that it does not look like
/// what it is?
pub static TURNED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// U+202A to U+202E, U+2066 to U+2069.
fn turns(w: &[u8]) -> bool {
    w[0] == 0xe2 && matches!((w[1], w[2]), (0x80, 0xaa..=0xae) | (0x81, 0xa6..=0xa9))
}
#[inline(never)]
fn has_turn(mut t: &[u8]) -> bool {
    if !t.contains(&0xe2) {
        return false;
    } // many bytes at once
    while let Some(i) = t.iter().position(|b| *b == 0xe2) {
        t = &t[i..];
        if t.len() > 2 && turns(t) {
            return true;
        }
        t = &t[1..];
    }
    false
}
/// Finds these: rustc denies them in literals and comments, and elsewhere they are errors. One for each line: the token
/// before it, the lint, and the place.
#[cold]
pub fn turned(g: &G) -> Vec<(u32, u8, (&'static File, usize))> {
    let mut l: Vec<(u32, u8, (&'static File, usize))> = vec![];
    for c in g.files.cuts.iter().filter(|c| c.file.items()) {
        let toks: Vec<u32> = (0..c.n).collect();
        for i in g.src[c.s..c.e].windows(3).enumerate().filter(|x| turns(x.1)).map(|x| c.s + x.0) {
            let q = c.base + toks.partition_point(|q| g.offset(c.base + q) <= i).max(1) as u32 - 1;
            let text = &g.src[c.s..i];
            let line = text.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
            if l.last().is_some_and(|x| std::ptr::eq(x.2 .0, c.file) && x.2 .1 >= c.s + line) {
                continue;
            }
            // Documentation counts as a literal.
            let doc = |t: &[u8], by: [&[u8]; 2]| by.iter().any(|b| t.starts_with(b));
            let doc = doc(text[line..].trim_ascii_start(), [b"///", b"//!"])
                || text
                    .windows(2)
                    .rposition(|w| w == b"/*")
                    .is_some_and(|i| doc(&text[i..], [b"/**", b"/*!"]));
            let literal = doc || matches!(g.tok(q) & 63, k::STR | k::CHAR);
            l.push((
                q,
                if literal {
                    crate::lint::l::text_direction_codepoint_in_literal
                } else {
                    crate::lint::l::text_direction_codepoint_in_comment
                },
                (c.file, i),
            ));
        }
    }
    l
}
/// The error with its place, which for some takes another go.
fn lex_err(g: &G, file: &'static File, p: usize, e: LexErr) -> CompileError {
    let mut buf: Vec<u32> = Vec::with_capacity(file.e - p + 2);
    let e = lex::lex(&g.src[..file.e + PAD], p, file.e, buf.as_mut_ptr(), &g.syms, Some(&mut vec![]), None)
        .err()
        .unwrap_or(e);
    let is_of_brackets = e.1.ends_with(" bracket") || e.1 == "unexpected closing delimiter";
    if let Some(error) = Some(())
        .filter(|_| is_of_brackets)
        .and_then(|_| crate::brackets::errors(g, file, p))
    {
        return error;
    }
    if e.1 != "unclosed bracket" {
        let (at, text) = crate::mistakes::in_text(g.src, e.0, e.1);
        return CompileError::at((file, at), text);
    }
    // It shows at the end of the file, but where it opens says more.
    let line = g.src[file.s..e.0].iter().filter(|c| **c == b'\n').count() + 1;
    CompileError::at((file, file.e), "this file contains an unclosed delimiter")
        .label(format!("the `{}` in line {line}", g.src[e.0] as char))
}

/// What came of a file: its chunks, and the number of the first of the files it names.
type Got = Result<(&'static File, Vec<Chunk>, usize), CompileError>;
struct Work<'g> {
    g: &'g G,
    queue: Mutex<Vec<Task>>,
    // tasks not finished
    left: AtomicUsize,
    // large ones are done one by one
    large: Mutex<Vec<(usize, &'static File, usize)>>,
    size: usize,
    ids: AtomicUsize,
    bytes: AtomicUsize,
    got: Mutex<Vec<(usize, Got)>>,
    cuts: Mutex<Vec<&'static Cut>>,
}
impl Work<'_> {
    /// Queues the files that `chunks` of `file` name. They get numbers in a row, from the one returned on.
    fn kids(&self, file: &'static File, chunks: &[Chunk]) -> usize {
        let n = chunks.iter().filter(|c| c.kid.is_some()).count();
        if n == 0 {
            return 0;
        }
        let (first, mut id, mut l, mut around) = (self.ids.fetch_add(n, Relaxed), 0, Vec::with_capacity(n), vec![]);
        for c in chunks {
            c.around(&mut around);
            let Some(Kid { tok, name, path }) = c.kid else { continue };
            // The last one is the module itself.
            let l0 = &around[..around.len() - 1];
            if path == NONE && l0.iter().rev().take_while(|x| x.1 == NONE).any(|x| x.0 == NONE) {
                fail(tok, IN_BLOCK);
            }
            let at = l0
                .iter()
                .filter(|x| x.0 != NONE)
                .fold((file.dir.clone(), file.rel), |d, x| inner_dir(self.g, d, x.0, x.1));
            l.push(Task { id: first + id, tok, name, path, at, up: file });
            id += 1;
        }
        self.left.fetch_add(n, SeqCst);
        // The one on top of the queue is the first: this does not matter.
        l.reverse();
        self.queue.lock().unwrap().extend(l);
        first
    }
    fn one(&self, t: &Task, room: &mut Room, got: &mut Vec<(usize, Got)>, cuts: &mut Vec<&'static Cut>) {
        let g = self.g;
        let r = guard(|| {
            let (file, p) = read(g, t, room);
            let n = file.e - file.s;
            let old = self.bytes.fetch_add(n, Relaxed);
            if old < MUCH && old + n >= MUCH {
                huge_pages(true);
            }
            if file.e - p > self.size {
                self.large.lock().unwrap().push((t.id, file, p));
                return None;
            }
            Some(lex_whole(g, file, p, room).and_then(|c| {
                cuts.push(c);
                guard(|| {
                    let l = collect::walk(g, c.base, c.base + c.n, collect::FILE);
                    let k = self.kids(file, &l);
                    (file, l, k)
                })
            }))
        });
        if let Some(r) = r.unwrap_or_else(|e| Some(Err(e))) {
            got.push((t.id, r));
        }
        self.left.fetch_sub(1, SeqCst);
    }
    /// Works on the queue until all is done, or `stop` says so.
    fn run(&self, stop: impl Fn(&Vec<Task>) -> bool) {
        let (mut room, mut got, mut cuts) = (Room::default(), vec![], vec![]);
        loop {
            let t = {
                let mut q = self.queue.lock().unwrap();
                if stop(&q) {
                    break;
                }
                q.pop()
            };
            match t {
                Some(t) => self.one(&t, &mut room, &mut got, &mut cuts),
                None => {
                    if self.left.load(SeqCst) == 0 {
                        break;
                    }
                    std::thread::yield_now();
                }
            }
        }
        self.got.lock().unwrap().extend(got);
        self.cuts.lock().unwrap().extend(cuts);
    }
}

/// Where to cut the text: after a `}` in column 0. One thread takes it whole: then its tokens lie together, on huge
/// pages where there are any.
fn chunks(src: &[u8], s0: usize, len: usize, threads: usize) -> Vec<(usize, usize)> {
    // `CHUNK` is for tests: chunks of a few bytes. There is room for `GAPS` of them.
    let want = small()
        .unwrap_or(if threads > 1 {
            ((len - s0) / (threads * 4)).clamp(64 << 10, 256 << 10)
        } else {
            usize::MAX
        })
        .max((len - s0) / (GAPS - 2));
    let (mut v, mut s) = (vec![], s0);
    while s < len || v.is_empty() {
        let mut e = s.saturating_add(want).min(len);
        while e < len && !(e > s0 + 2 && src[e - 1] == b'\n' && src[e - 2] == b'}' && src[e - 3] == b'\n') {
            e += 1;
        }
        v.push((s, e));
        s = e;
    }
    v
}
fn small() -> Option<usize> {
    static C: OnceLock<Option<usize>> = OnceLock::new();
    *C.get_or_init(|| std::env::var("CHUNK").ok().and_then(|x| x.parse().ok()))
}
/// Joins separately lexed chunks: links them with GAP tokens and pairs brackets across them. Only a
/// module body may span chunks; anything else means a bad split point.
fn stitch(toks: *mut u32, cuts: &[Cut], res: Vec<lex::Loose>) -> bool {
    let mut open: Vec<usize> = vec![];
    for (i, l) in res.into_iter().enumerate() {
        let (base, n) = (cuts[i].base as usize, cuts[i].n as usize);
        unsafe {
            for c in l.close {
                let (Some(o), c) = (open.pop(), base + c as usize) else {
                    return false;
                };
                if c - o >= 1 << 26 {
                    return false;
                }
                *toks.add(o) = lex::tok(k::LC, (c - o) as u32);
            }
            for o in l.open {
                let o = o as usize;
                if *toks.add(base + o) != k::LC || o < 2 || *toks.add(base + o - 2) != kw(s::MOD) {
                    return false;
                }
                open.push(base + o);
            }
            if let Some(c) = cuts.get(i + 1) {
                *toks.add(base + n) = lex::tok(k::GAP, c.base - cuts[i].base - n as u32);
            }
        }
    }
    open.is_empty()
}
/// Lexes a file in chunks and walks the items in each; its text from `p` on, the tokens to `base` and after. If
/// anything is wrong and there are several, then maybe with the guess where to cut, and all is done again in one piece:
/// so errors never depend on the number of threads. `first`: what must be done before any item is walked, but not
/// before the lexer runs.
fn lex_all(
    g: &G,
    first: impl FnOnce() -> Result<(), CompileError> + Send,
    file: &'static File,
    p: usize,
    base: usize,
    threads: usize,
    start: u8,
    cuts: &mut Vec<&'static Cut>,
) -> Result<Vec<Chunk>, CompileError> {
    let mut l = chunks(g.src, p, file.e, threads);
    let mut first = Some(first);
    if l.len() == 1 || threads == 1 {
        first.take().unwrap()()?;
    }
    loop {
        let one = l.len() == 1;
        let tp = g.toks as usize;
        let at = |i: usize| base + l[i].0 - p + i;
        let lex = |i: usize| {
            let ((s, e), base, mut open) = (l[i], at(i), lex::Loose::default());
            let out = unsafe { (tp as *mut u32).add(base) };
            if !one {
                soon_used(out as *mut u8, (e - s) / 2);
            }
            let n =
                lex::lex(&g.src[..file.e + PAD], s, e, out, &g.syms, None, if one { None } else { Some(&mut open) })?;
            text(g, s, e)?;
            // Who needs a place later should not have to wait for others.
            let lines = if one || !g.loud {
                OnceLock::new()
            } else {
                crate::lex::ends(g.src, s, e).into()
            };
            if open
                .open
                .iter()
                .any(|o| *o < 2 || g.tok((base + *o as usize - 2) as u32) != kw(s::MOD))
            {
                return Err(LexErr(0, ""));
            }
            Ok(((n, lines), open))
        };
        let walk = |i: usize, r: Result<((usize, OnceLock<Vec<u32>>), lex::Loose), LexErr>| {
            r.map(|((n, lines), open)| {
                (
                    (n, lines),
                    open,
                    guard(|| {
                        collect::walk(g, at(i) as u32, (at(i) + n) as u32, if i == 0 { start } else { collect::MIDDLE })
                    }),
                )
            })
        };
        let res = if let Some(f) = first.take() {
            // 1: `first` is done, 2: it failed.
            let (state, f, next, out) =
                (AtomicU32::new(0), Mutex::new(Some(f)), AtomicUsize::new(0), Mutex::new((vec![], None)));
            par(threads, |w| {
                if w == 0 {
                    let f = f.lock().unwrap().take().unwrap();
                    // Whatever happens, the others must not wait for ever.
                    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
                    let bad = match &r {
                        Ok(Ok(())) => false,
                        _ => true,
                    };
                    match r {
                        Ok(Err(e)) => out.lock().unwrap().1 = Some(e),
                        Err(e) => {
                            state.store(2, Release);
                            std::panic::resume_unwind(e)
                        }
                        _ => {}
                    }
                    state.store(1 + bad as u32, Release);
                }
                let (mut later, mut done) = (vec![], vec![]);
                loop {
                    let i = next.fetch_add(1, Relaxed);
                    if i >= l.len() {
                        break;
                    }
                    let r = lex(i);
                    if state.load(Acquire) == 1 {
                        done.push((i, walk(i, r)));
                    } else {
                        later.push((i, r));
                    }
                }
                let mut n = 0u32;
                while state.load(Acquire) == 0 {
                    n += 1;
                    if n % 256 == 0 {
                        std::thread::yield_now();
                    } else {
                        std::hint::spin_loop();
                    }
                }
                if state.load(Acquire) == 1 {
                    done.extend(later.into_iter().map(|(i, r)| (i, walk(i, r))));
                }
                out.lock().unwrap().0.extend(done);
            });
            let (mut v, e) = out.into_inner().unwrap();
            if let Some(e) = e {
                return Err(e);
            }
            v.sort_unstable_by_key(|x| x.0);
            v.into_iter().map(|x| x.1).collect()
        } else {
            par::map(threads, l.len(), |_| (), |_, i| walk(i, lex(i)))
        };
        let (mut loose, mut walks, mut bad, mut done) = (vec![], vec![], None, vec![]);
        for (i, r) in res.into_iter().enumerate() {
            let mut add = |(n, lines): (usize, OnceLock<Vec<u32>>)| {
                done.push(Cut {
                    s: l[i].0,
                    e: l[i].1,
                    base: at(i) as u32,
                    n: n as u32,
                    file,
                    offs: OnceLock::new(),
                    lines,
                    line: OnceLock::new(),
                })
            };
            match r {
                Ok((n, x, Ok(w))) => {
                    add(n);
                    loose.push(x);
                    walks.push(w);
                }
                Ok((n, _, Err(e))) => {
                    add(n);
                    bad = Some(e);
                    break;
                }
                Err(e) => {
                    bad = Some(if one {
                        lex_err(g, file, p, e)
                    } else {
                        CompileError::new(0, "")
                    });
                    break;
                }
            }
        }
        if one || bad.is_none() && stitch(g.toks as *mut u32, &done, loose) {
            for c in done {
                cuts.push(Box::leak(Box::new(c)));
            }
            if let Some(e) = bad {
                return Err(e);
            }
            // Is the whole file cut out?
            if walks[0][0].off {
                walks.truncate(1);
            }
            return Ok(walks.into_iter().flatten().collect());
        }
        // What the first go has noted is from other places.
        g.unnote(base as u32..(at(l.len() - 1) + l[l.len() - 1].1 - l[l.len() - 1].0) as u32 + 1);
        unsafe {
            std::ptr::write_bytes(g.syms.blocks.add(p >> 6), 0, (file.e >> 6) + 1 - (p >> 6));
        }
        l = vec![(p, file.e)];
    }
}

fn newlines(s: &[u8]) -> u32 {
    s.chunks(128)
        .map(|s| s.iter().map(|c| (*c == b'\n') as u8).sum::<u8>() as u32)
        .sum()
}
impl Cut {
    pub fn new(s: usize, e: usize, base: u32, n: u32, file: &'static File) -> Cut {
        Cut {
            s,
            e,
            base,
            n,
            file,
            offs: OnceLock::new(),
            lines: OnceLock::new(),
            line: OnceLock::new(),
        }
    }
    /// Its file has been changed, see edits.rs: which of its tokens are where now, in the order of the old ones: (from
    /// here on, there, how many).
    pub fn is_now(&self, same: Vec<(u32, u32, u32)>) {
        NOW.write().unwrap().insert(self.base, Box::leak(Box::new(same)));
        EDITED.store(true, Relaxed);
    }
}
/// By the first token of a stretch: see `Cut::is_now`. There may be several `Cut`s for one.
static NOW: std::sync::RwLock<std::collections::BTreeMap<u32, &'static Vec<(u32, u32, u32)>>> =
    std::sync::RwLock::new(std::collections::BTreeMap::new());
/// Has any file been changed since it was read?
static EDITED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Reads the file of `old` once more, which has `text` now.
pub fn again(g: &'static G, old: &'static Cut, text: &[u8]) -> Result<&'static Cut, CompileError> {
    let s = known(g, text).unwrap_or_else(|| {
        let s = crate::shared::take_text(text.len() + PAD);
        unsafe {
            std::ptr::copy_nonoverlapping(text.as_ptr(), (g.src.as_ptr() as *mut u8).add(s), text.len());
        }
        learn(text, s);
        s
    });
    let (s, p) = head(g, s, s + text.len());
    let f = old.file;
    let e = s + text.len() - (text.len() - text.strip_prefix(b"\xef\xbb\xbf").unwrap_or(text).len());
    let file: &'static File = Box::leak(Box::new(File {
        path: f.path,
        s,
        e,
        dir: f.dir.clone(),
        rel: f.rel,
        up: f.up,
        deep: f.deep,
        at: f.at,
        rank: f.rank.load(Relaxed).into(),
        lines: OnceLock::new(),
        inc: f.inc,
        by: f.by,
    }));
    lex_whole(g, file, p, &mut Room::default())
}
impl G {
    /// Where the token at `q` is now, if its file was changed since: the same place if not, or if it is gone.
    #[inline]
    pub fn newest(&self, q: u32) -> u32 {
        if EDITED.load(Relaxed) && q < X0 {
            self.newest1(q)
        } else {
            q
        }
    }
    #[cold]
    fn newest1(&self, mut q: u32) -> u32 {
        let now = NOW.read().unwrap();
        while let Some(same) = self.cut(q).and_then(|c| now.get(&c.base)) {
            let i = same.partition_point(|x| x.0 <= q);
            match i.checked_sub(1).map(|i| same[i]).filter(|x| q - x.0 < x.2) {
                Some(x) => q = x.1 + (q - x.0),
                None => break,
            }
        }
        q
    }
}
impl File {
    /// Is it the root of a crate, or that of a module, and nothing that a macro asked for?
    pub fn is_module(&self) -> bool {
        self.inc == NONE && self.by == 0 && !self.path.starts_with('<')
    }
    /// One of an image.
    pub fn old(path: &'static str, s: usize, e: usize, rank: u32) -> File {
        File {
            path,
            s,
            e,
            dir: String::new(),
            rel: 0,
            up: None,
            deep: 0,
            at: 0,
            rank: rank.into(),
            lines: OnceLock::new(),
            inc: NONE,
            by: 0,
        }
    }
}
impl Files {
    /// The root file has `len` bytes, and its place starts at `at`.
    pub fn new(at: crate::image::Free, len: usize) -> Files {
        let end = |at: usize| (at + len + PAD + GAPS).next_multiple_of(crate::util::PAGE);
        Files {
            text: end(at.text).into(),
            toks: end(at.toks).into(),
            old: Phase::new(vec![]),
            wanted: Default::default(),
            others: Phase::new(vec![]),
            cuts: Phase::new(vec![]),
            late: Default::default(),
            room: Default::default(),
            named: Default::default(),
            placed: Default::default(),
            reused: Default::default(),
            dirs: Default::default(),
            fixed: false.into(),
            kept: Phase::new(false),
            known: Phase::new(vec![]),
            large: Phase::new(usize::MAX),
        }
    }
    /// For files, each by where its text begins: its path and a token of it.
    #[cold]
    pub fn named(&self, files: &[u32]) -> Vec<(&'static str, u32)> {
        let nth: HashMap<u32, usize> = files.iter().enumerate().map(|(i, f)| (*f, i)).collect();
        let mut r = vec![("", 0); files.len()];
        let mut set = |s: usize, path: &'static str, q: u32| {
            if let Some(i) = nth.get(&(s as u32)) {
                r[*i] = (path, q);
            }
        };
        for o in self.old.iter().chain(self.others.iter()) {
            for c in o.l.cuts {
                let f = c[4] as usize;
                set(o.l.files[f][1] as usize, o.l.path(f), c[2] as u32);
            }
        }
        for c in self.cuts.iter().chain(self.late.lock().unwrap().iter()) {
            set(c.file.s, c.file.path, c.base);
        }
        r
    }
    /// Those of this crate, in the order of the source, and of the macros that name them. (Those of the library are
    /// thousands, which `all` reads in.)
    pub fn own(&self) -> Vec<&'static Cut> {
        let mut l: Vec<&Cut> = self.cuts.iter().chain(self.late.lock().unwrap().iter()).copied().collect();
        l.sort_by_key(|c| c.base);
        l
    }
    /// The same in any order.
    pub fn mine(&self) -> impl Iterator<Item = &'static Cut> + '_ {
        self.cuts.iter().copied().chain(self.late.lock().unwrap().clone())
    }
    /// Those of all crates, in the order of these and then of the source.
    pub fn all(&self) -> Vec<&'static Cut> {
        let mut l: Vec<&Cut> = self
            .cuts
            .iter()
            .chain(self.late.lock().unwrap().iter())
            .copied()
            .chain(self.old.iter().chain(self.others.iter()).flat_map(|o| o.all()))
            .collect();
        l.sort_by_key(|c| c.base);
        l
    }
    /// The last of those that were there before bodies are compiled that begins at most at token `q`. `before`: before
    /// it.
    fn last(&self, q: u32, before: bool) -> Option<&'static Cut> {
        let is = |b: u32| if before { b < q } else { b <= q };
        // Pieces of the crates of a project lie in no order.
        let of = crate::shared::crate_of_piece(q - before as u32);
        if let Some(o) = crate::project::left(of).and_then(|l| l.files) {
            let i = o.l.cuts.partition_point(|c| is(c[2] as u32));
            return Some(o.cut(i.checked_sub(1)?));
        }
        let i = self.cuts.partition_point(|c| is(c.base));
        if i != 0 {
            return Some(self.cuts[i - 1]);
        }
        // A program on many crates asks this for each body of theirs.
        let i = self.old.partition_point(|o| is(o.l.cuts[0][2] as u32));
        let o = &self.old[i.checked_sub(1)?];
        Some(o.cut(o.l.cuts.partition_point(|c| is(c[2] as u32)) - 1))
    }
    /// All files of this crate that were read, in the order of the source.
    pub fn list(&self) -> Vec<&'static File> {
        let late = self.late.lock().unwrap();
        let mut l: Vec<&File> = self.cuts.iter().chain(late.iter()).map(|c| c.file).collect();
        l.sort_by_key(|f| (f.rank.load(Relaxed), &f.path));
        l.dedup_by_key(|f| (f.rank.load(Relaxed), &f.path));
        l
    }
}
/// A rule for make: the program and all files it was made from.
pub fn dep_info(g: &G, out: &str) -> String {
    let all = g.files.list();
    let mut l: Vec<String> = all
        .iter()
        .map(|f| f.path.strip_prefix(TEXT).unwrap_or(&f.path))
        .filter(|p| !p.starts_with('<'))
        .map(|p| p.replace(' ', "\\ "))
        .collect();
    let mut seen = std::collections::HashSet::new();
    l.retain(|p| seen.insert(p.clone()));
    let mut env: Vec<String> = all
        .iter()
        .filter_map(|f| {
            if let Some(n) = f.path.strip_prefix(ENV) {
                Some(format!(
                    "# env-dep:{n}={}\n",
                    String::from_utf8_lossy(&g.src[f.s..f.e])
                        .replace('\\', "\\\\")
                        .replace('\n', "\\n")
                        .replace('\r', "\\r")
                ))
            } else {
                f.path.strip_prefix(UNSET).map(|n| format!("# env-dep:{n}\n"))
            }
        })
        .collect();
    env.sort();
    if !env.is_empty() {
        env.insert(0, "\n".into());
    }
    format!(
        "{}: {}\n\n{}{}",
        out.replace(' ', "\\ "),
        l.join(" "),
        l.iter().map(|f| format!("{f}:\n")).collect::<String>(),
        env.concat()
    )
}
/// Loads the crate: `len` bytes of the root file are in place. `rt`: what the compiler adds to core. `threads`: how
/// many there are; if `more`, they may be more, depending on the size. `first`: see `lex_all`.
pub fn load(
    g: &G,
    first: impl FnOnce() -> Result<(), CompileError> + Send,
    at: crate::image::Free,
    len: usize,
    rt: &str,
    threads: &mut usize,
    more: bool,
) -> Result<Vec<Chunk>, CompileError> {
    if at.toks.max((at.text + TOKS).saturating_sub(MADE)) + len > TOKS - GAPS - 2 * crate::util::PAGE {
        fail(0, "file too large");
    }
    let end = at.text + len;
    let (s, p) = head(g, at.text, end);
    let lone = lone(g);
    let root: &'static File = Box::leak(Box::new(File {
        path: g.path.clone().leak(),
        s,
        e: end,
        dir: dir_of(&g.path),
        rel: 0,
        up: None,
        deep: 0,
        at: 0,
        rank: 0.into(),
        lines: OnceLock::new(),
        inc: NONE,
        by: 0,
    }));
    let mut own = vec![]; // `first` adds those of other crates
    let chunks =
        lex_all(g, first, root, p, at.toks + p - at.text, if lone { 1 } else { *threads }, collect::CRATE, &mut own);
    let all = g.files.cuts.get_mut();
    all.extend(own); // also with an error, to find its line
    let mut chunks = chunks?;
    g.files.dirs.lock().unwrap().insert(*g.root, Dir::File(root));
    if chunks.iter().any(|c| c.kid.is_some()) {
        let w = Work {
            g,
            queue: Default::default(),
            left: 0.into(),
            large: Default::default(),
            size: if !lone && (more || *threads > 1) {
                small().unwrap_or(PIECE)
            } else {
                usize::MAX
            },
            ids: 0.into(),
            bytes: len.into(),
            got: Default::default(),
            cuts: Default::default(),
        };
        w.kids(root, &chunks);
        *g.files.large.get_mut() = if lone {
            usize::MAX
        } else {
            g.files.text.load(Relaxed) + *threads * BIG
        };
        // A small crate is read before the others have woken up.
        loop {
            w.run(|q| {
                g.syms.crowded()
                    || !lone
                        && q.len() > 1
                        && (if more {
                            w.bytes.load(Relaxed) > 32 << 10
                        } else {
                            *threads > 1
                        })
            });
            if g.syms.crowded() {
                g.syms.get_mut().grow();
            } else {
                break;
            }
        }
        if !w.queue.lock().unwrap().is_empty() {
            if more {
                *threads = 8;
            }
            if *threads > 1 && g.syms.small() {
                g.syms.get_mut().grow();
            }
        }
        loop {
            while w.left.load(SeqCst) != 0 {
                if g.syms.crowded() {
                    g.syms.get_mut().grow();
                }
                par(if lone { 1 } else { *threads }, |_| w.run(|_| g.syms.crowded()));
            }
            let l = std::mem::take(&mut *w.large.lock().unwrap());
            if l.is_empty() {
                break;
            }
            for (id, file, p) in l {
                let r = guard(|| {
                    let n = file.e - p + GAPS;
                    let base = if g.win.no != 0 {
                        crate::shared::take_tokens(g.win.no, n)
                    } else {
                        Room::take(&g.files.toks, n, TOKS)
                    };
                    if more {
                        *threads = (*threads).max(8.min(1 + (file.e - p) / (32 << 10)));
                    }
                    base
                })
                .and_then(|base| lex_all(g, || Ok(()), file, p, base, *threads, collect::FILE, all))
                .map(|l| {
                    let k = w.kids(file, &l);
                    (file, l, k)
                });
                w.got.lock().unwrap().push((id, r));
            }
        }
        if more {
            *threads = (*threads).min(1 + w.bytes.load(Relaxed) / (32 << 10));
        }
        all.extend(w.cuts.into_inner().unwrap());
        all.sort_unstable_by_key(|c| c.base);
        let mut got = w.got.into_inner().unwrap();
        got.sort_unstable_by_key(|x| x.0);
        let mut got: Vec<Option<Got>> = got.into_iter().map(|x| Some(x.1)).collect();
        chunks = in_order(g, chunks, 0, &mut got)?;
    }
    if !rt.is_empty() {
        chunks.extend(own_file(g, "<runtime>", rt, RUNTIME)?);
    }
    Ok(chunks)
}
/// A file that comes with the compiler.
fn own_file(g: &G, name: &str, text: &str, rank: u32) -> Result<Vec<Chunk>, CompileError> {
    let mut room = Room::new(g, text.len() + PAD);
    let (s, e) = (room.s, room.s + text.len());
    unsafe {
        std::ptr::copy_nonoverlapping(text.as_ptr(), (g.src.as_ptr() as *mut u8).add(s), text.len());
    }
    let file: &'static File = Box::leak(Box::new(File {
        path: String::from(name).leak(),
        s,
        e,
        dir: String::new(),
        rel: 0,
        up: None,
        deep: 0,
        at: 0,
        rank: rank.into(),
        lines: OnceLock::new(),
        inc: NONE,
        by: 0,
    }));
    let c = lex_whole(g, file, s, &mut room)?;
    let all = g.files.cuts.get_mut();
    all.push(c);
    all.sort_unstable_by_key(|c| c.base);
    Ok(collect::walk(g, c.base, c.base + c.n, collect::MIDDLE))
}
/// Puts the chunks of all files in the order of the source, or returns the first error in it. `first`: the number of
/// the first file that `chunks` name.
fn in_order(g: &G, chunks: Vec<Chunk>, first: usize, got: &mut [Option<Got>]) -> Result<Vec<Chunk>, CompileError> {
    let mut out: Vec<Chunk> = vec![];
    let mut rank = 0;
    // What is left of the files around.
    let mut stack = vec![(chunks.into_iter(), first)];
    while let Some((l, next)) = stack.last_mut() {
        let Some(c) = l.next() else {
            stack.pop();
            continue;
        };
        let kid = c.kid.is_some();
        out.push(c);
        if !kid {
            continue;
        }
        *next += 1;
        let (file, mut l, k) = got[*next - 1].take().unwrap()?;
        rank += 1;
        file.rank.store(rank, Relaxed);
        // `#![cfg]` takes the whole module away.
        if l[0].off {
            out.last_mut().unwrap().unname();
        }
        l[0].file = Some(file);
        stack.push((l.into_iter(), k));
    }
    let _ = g;
    Ok(out)
}
impl G {
    /// Notes where modules have their files: chunk `c` starts in module `cur`, and `num` gives the number of one of its
    /// modules.
    pub fn note_dirs(&self, c: &Chunk, cur: u32, num: impl Fn(u32) -> u32) {
        if c.file.is_none() && c.paths.is_empty() {
            return;
        }
        let mut d = self.files.dirs.lock().unwrap();
        if let Some(f) = c.file {
            d.insert(cur, Dir::File(f));
        }
        for &(m, p) in &c.paths {
            d.insert(num(m), Dir::Path(p));
        }
    }
    /// The same for module `m` that a macro made, with `#[path]`.
    pub fn note_path(&self, m: u32, path: u32) {
        self.files.dirs.lock().unwrap().insert(m, Dir::Path(path));
    }
    /// Reads the file of module `m`, called `name`, that a macro declared at `tok` in module `up`. Returns where its
    /// tokens start and end.
    pub fn load_late(&self, m: u32, up: u32, name: u32, path: u32, tok: u32) -> (u32, u32) {
        let mut around = vec![];
        let (mut x, mut file) = (up, None);
        // Out of a file that `include!` put there: relative to that.
        let inc = self.cut(self.srcpos(tok)).map(|c| c.file).filter(|f| f.inc != NONE);
        let mut at = loop {
            if let Some(f) = inc.filter(|f| f.inc == x) {
                file.get_or_insert(f);
                break (f.dir.clone(), 0);
            }
            let d = self.files.dirs.lock().unwrap().get(&x).copied();
            match d {
                Some(Dir::File(f)) => {
                    file.get_or_insert(f);
                    break (f.dir.clone(), f.rel);
                }
                Some(Dir::Path(p)) => around.push((0, p)),
                None if self.modules[x as usize].block => {
                    if path == NONE && around.iter().all(|a| a.1 == NONE) {
                        fail(tok, IN_BLOCK)
                    }
                }
                None => around.push((self.modules[x as usize].name, NONE)),
            }
            x = self.modules[x as usize].parent;
        };
        for (n, p) in around.into_iter().rev() {
            at = inner_dir(self, at, n, p);
        }
        // One room for all: a crate may have hundreds of these files.
        let mut room = self.files.room.lock().unwrap_or_else(|e| e.into_inner());
        let (file, p) = read(self, &Task { id: 0, tok, name, path, at, up: file.unwrap() }, &mut room);
        let c = lex_whole(self, file, p, &mut room).unwrap_or_else(|e| std::panic::resume_unwind(Box::new(e)));
        self.files.late.lock().unwrap().push(c);
        if *self.mac.procs {
            self.files.named.lock().unwrap().push((m, c));
        }
        self.files.dirs.lock().unwrap().insert(m, Dir::File(file));
        (c.base, c.base + c.n)
    }
    /// What `include!` and the like need, for the call at `at`. Files are found from the one with the outermost call.
    pub fn beside(&self, at: u32, name: &str) -> String {
        self.cut(self.srcpos(at))
            .map_or(name.into(), |c| join(&dir_of(c.file.path.strip_prefix(TEXT).unwrap_or(&c.file.path)), name))
    }
    /// `name`: a path, whose tokens are wanted; one after `TEXT`; or a variable after `ENV`, for which `UNSET` and its
    /// name may come. Each is read once, and the image of a library has all of them, as its bodies are compiled later
    /// and elsewhere: what is not known when that is made is noted, and then all is done again. `into`: the module that
    /// gets the items in it, or `NONE`.
    pub fn asset(&self, at: u32, name: &str, into: u32) -> Result<&'static Cut, String> {
        let q = self.srcpos(at);
        let not_set = name.strip_prefix(ENV).map(|n| format!("{UNSET}{n}"));
        let is =
            |c: &&'static Cut| (c.file.path == name || Some(c.file.path) == not_set.as_deref()) && c.file.inc == NONE;
        if !self.mine(q) {
            let k = self.crate_at(q).root;
            return self
                .files
                .old
                .iter()
                .chain(self.files.others.iter())
                .filter(|o| self.crate_at(o.l.cuts[0][2] as u32).root == k)
                .flat_map(|o| o.all())
                .find(|c| is(&c))
                .ok_or_else(|| format!("couldn't find `{name}` in the library"));
        }
        let mut room = self.files.room.lock().unwrap_or_else(|e| e.into_inner());
        if into == NONE {
            if let Some(c) = self.files.late.lock().unwrap().iter().find(|c| is(c)) {
                return Ok(c);
            }
        }
        let toks = !name.starts_with('<');
        let mut path = name.to_string();
        let mut f = if let Some(v) = name.strip_prefix(ENV) {
            match &self.given {
                Some(l) => l.get(name).map(|t| From::Text(t)),
                None => self.var(v).map(|x| From::Text(x.leak().as_bytes())),
            }
            .unwrap_or_else(|| {
                path = not_set.unwrap();
                From::Text(&[])
            })
        } else {
            From::open(
                self,
                if self.given.is_some() {
                    name
                } else {
                    name.strip_prefix(TEXT).unwrap_or(name)
                },
            )
            .map_err(|e| e.to_string())?
        };
        let (s, e) = fill(self, &mut f, &mut room).map_err(|e| e.to_string())?;
        let up = self.cut(q).map(|c| c.file);
        let deep = up.map_or(0, |f| f.deep) + 1;
        if deep > DEEP {
            return Err("files are nested too deeply".into());
        }
        // An earlier go would have had it, but for an error that comes now.
        // The names in one with tokens need their numbers before any body is read. Another one may come late, unless
        // the image is there by now, which must have it.
        let needed = into == NONE && (toks || *self.files.kept);
        if needed && self.files.fixed.load(Relaxed) && !self.files.known.iter().any(|x| x == name) {
            self.files.wanted.lock().unwrap().push(name.into());
            if toks {
                fail(at, "`include!` is read in another go");
            }
        }
        let (s, p) = if toks { head(self, s, e) } else { (s, s) };
        // Before an expression a first line `#!..` is an error.
        let p = if into == NONE { s } else { p };
        let file: &'static File = Box::leak(Box::new(File {
            dir: dir_of(&path),
            path: path.leak(),
            s,
            e,
            rel: 0,
            up,
            deep,
            at: 0,
            rank: u32::MAX.into(),
            lines: OnceLock::new(),
            inc: into,
            by: at,
        }));
        let c = if toks {
            lex_whole(self, file, p, &mut room).unwrap_or_else(|e| std::panic::resume_unwind(Box::new(e)))
        } else {
            if room.te - room.t < 2 {
                room.toks(self, 2);
            }
            room.t += 2;
            &*Box::leak(Box::new(Cut::new(s, e, room.t as u32 - 2, 0, file)))
        };
        self.files.late.lock().unwrap().push(c);
        Ok(c)
    }
    /// Reads all that can be seen to be needed in bodies, once the items are known: names in included files must have
    /// their numbers before any body is read, and an image is made before that.
    pub fn assets(&self) {
        if self.given.is_none() && self.syms.occurs("include_str") {
            crate::attrform::files_of_docs(self);
        }
        let get = |q: u32, n: &str| {
            let _ = guard(|| self.asset(q, n, NONE));
        };
        let root = self.cut(self.base.tok).map_or(0, |c| c.base);
        for n in self.files.known.iter() {
            get(root, n);
        }
        if let Some(l) = &self.given {
            let have: Vec<&str> = self.files.all().iter().map(|c| &*c.file.path).collect();
            let mut l: Vec<&String> = l
                .keys()
                .filter(|n| {
                    !have.contains(&&***n) && (!n.starts_with('<') || n.starts_with(TEXT) || n.starts_with(ENV))
                })
                .collect();
            l.sort();
            for n in l {
                get(root, n);
            }
        }
        if ["include", "include_str", "include_bytes", "env", "option_env"]
            .iter()
            .any(|n| self.syms.occurs(n))
        {
            let look = |a: u32, b: u32| {
                for q in a..b {
                    let t = self.tok(q);
                    if t & 63 != k::MACID
                        || !(s::INCLUDE..=s::OPTION_ENV).contains(&(t >> 6))
                        || self.tok(q + 1) != k::BANG
                    {
                        continue;
                    }
                    let (o, n) = (q + 2, t >> 6);
                    let env = n >= s::ENV;
                    let Some((v, _)) = self.plain_str(o + 1, o + (self.tok(o) >> 6)) else {
                        continue;
                    };
                    get(
                        q,
                        &if env {
                            format!("{ENV}{v}")
                        } else {
                            format!("{}{}", if n == s::INCLUDE { "" } else { TEXT }, self.beside(q, &v))
                        },
                    );
                }
            };
            for (s, e) in self.expansions() {
                look(s, e);
            }
            for c in self.files.cuts.iter() {
                look(c.base, c.base + c.n);
            }
            // Files that these name follow.
            let mut i = 0;
            loop {
                let Some(c) = self.files.late.lock().unwrap().get(i).copied() else {
                    break;
                };
                look(c.base, c.base + c.n);
                i += 1;
            }
        }
        self.files.fixed.store(true, Relaxed);
    }
    /// The string at `q`, and what is behind it, if no macro of the crate has to be expanded for that.
    fn plain_str(&self, q: u32, e: u32) -> Option<(String, u32)> {
        let t = self.tok(q);
        if q >= e {
            return None;
        }
        if t & 63 == k::STR {
            return Some((sym_text(self, t >> 6), q + 1));
        }
        if t & 63 != k::MACID || self.tok(q + 1) != k::BANG {
            return None;
        }
        let (mut a, b) = (q + 3, q + 2 + (self.tok(q + 2) >> 6));
        let mut o = String::new();
        match t >> 6 {
            s::ENV => {
                let (n, _) = self.plain_str(a, b)?;
                let c = self.asset(q, &format!("{ENV}{n}"), NONE).ok()?;
                o = String::from_utf8_lossy(&self.src[c.s..c.e]).into();
            }
            s::CONCAT => {
                while a < b {
                    let (x, c) = self.plain_str(a, b)?;
                    o += &x;
                    a = c + 1;
                }
            }
            _ => return None,
        }
        Some((o, b + 1))
    }
    /// The stretch of source with the token at `q`, if it has any.
    pub fn cut(&self, q: u32) -> Option<&'static Cut> {
        let has = |c: &&'static Cut| q - c.base <= c.n;
        if let Some(c) = self.files.last(q, false).filter(has) {
            return Some(c);
        }
        self.files
            .late
            .lock()
            .unwrap()
            .iter()
            .copied()
            .filter(|c| c.base <= q)
            .find(has)
    }
    /// For sorting by place in the source: the order in which files were read, and so of tokens in different ones, is
    /// not always the same.
    pub fn order(&self, q: u32) -> (u32, &'static str, u32) {
        match self.cut(q) {
            None => (if q == NONE { NONE } else { 0 }, "", q),
            Some(c) => {
                let r = c.file.rank.load(Relaxed);
                (r, if r == u32::MAX { &c.file.path } else { "" }, q - if r == u32::MAX { c.base } else { 0 })
            }
        }
    }
    /// Line of offset `o` in `c`, and where that begins.
    pub fn line_in(&self, c: &'static Cut, o: usize) -> (u32, usize) {
        let lines = |c: &'static Cut| c.lines.get_or_init(|| crate::lex::ends(self.src, c.s, c.e));
        let first = *c.line.get_or_init(|| {
            // The cuts of a file are next to each other.
            match self.files.last(c.base, true) {
                Some(b) if std::ptr::eq(b.file, c.file) && b.e == c.s => {
                    self.line_in(b, b.s).0 + lines(b).last().unwrap()
                }
                _ => 1 + newlines(&self.src[c.file.s..c.s]),
            }
        });
        let i = (o - c.s) / LINES;
        let (b, n) = crate::lex::line_at(self.src, c.file.s, c.s + i * LINES, o);
        (first + lines(c)[i] + n, b)
    }
    /// Line and column at offset `o` of `file`.
    pub fn line(&self, file: &File, o: usize) -> (usize, usize) {
        // The number of newlines before each block.
        const B: usize = 4096;
        let count = |s: &[u8]| {
            s.chunks(128)
                .map(|s| s.iter().map(|c| (*c == b'\n') as u8).sum::<u8>() as usize)
                .sum::<usize>()
        };
        let t = &self.src[file.s..file.e];
        let mut o = (o - file.s).min(t.len());
        // The end of the file is not on a line of its own behind the last newline, but one further on the last line.
        let behind = o == t.len() && t.last() == Some(&b'\n');
        o -= behind as usize;
        let l = file.lines.get_or_init(|| {
            let mut n = 0;
            t.chunks(B)
                .chain([&[][..]])
                .map(|s| {
                    let m = n;
                    n += count(s) as u32;
                    m
                })
                .collect()
        });
        let a = t[..o].iter().rposition(|c| *c == b'\n').map_or(0, |a| a + 1);
        (
            1 + l[o / B] as usize + count(&t[o / B * B..o]),
            String::from_utf8_lossy(&t[a..o]).chars().count() + 1 + behind as usize,
        )
    }
}
