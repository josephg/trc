//! Source files: finds, reads, lexes and walks them. Design: docs/design/crates.md, "Files".
//!  Text of files and tokens lie in one space each (`X0`). A file is lexed and walked by one thread, different files by
//! several; each is a `Cut`, which knows where its text and where its tokens start. The root file comes first. What
//! its `mod x;` name is read by threads that share a
//! queue: whoever has walked a file queues what that names. `join` then puts all chunks in the order they would have if
//! each file stood in the place of its `mod x;`, so numbers and messages depend neither on the schedule nor on what is
//! in which file.
mod asked;
mod cut;
mod find;
mod modules;
mod places;

pub use cut::{turned, TURNED};
pub use modules::load;
pub use places::dep_info;

use crate::{
    glob::*,
    mac,
    memory::will_fill,
    util::{Phase, SetOnce},
};
use cut::lex_whole;
use find::head;
use std::collections::HashMap;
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
    inc: Option<ModId>,
    /// Where the `include!` is, or 0.
    pub by: u32,
}
impl File {
    /// Does it hold items? Not one that an `include!` in a body puts there.
    pub fn items(&self) -> bool {
        self.at != 0 || self.inc.is_some() || self.by == 0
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
pub struct Libs(ToldRef<Known>);
impl std::ops::Deref for Libs {
    type Target = Known;
    fn deref(&self) -> &Known {
        self.0.get().expect("set by `new`")
    }
}
pub struct Known {
    l: Lib,
    files: Vec<ToldRef<File>>,
    cuts: Vec<ToldRef<Cut>>,
}
impl Known {
    fn new(l: Lib) -> &'static Known {
        let (files, cuts) = (vec![ToldRef::new(None); l.files.len()], vec![ToldRef::new(None); l.cuts.len()]);
        Box::leak(Box::new(Known { l, files, cuts }))
    }
}
impl Libs {
    pub fn new(l: Lib) -> Libs {
        Libs(ToldRef::new(Some(Known::new(l))))
    }
    /// One more stretch, behind all others.
    pub fn add(&self, c: &'static Cut) {
        let (f, mut files, mut cuts) = (c.file, self.l.files.to_vec(), self.l.cuts.to_vec());
        let mut paths = self.l.paths.to_vec();
        let path = (paths.len() as u64) << 32 | f.path.len() as u64;
        paths.extend(f.path.as_bytes());
        files.push([path, f.s as u64, f.e as u64, f.rank.load(Relaxed) as u64]);
        cuts.push([c.s as u64, c.e as u64, c.base as u64, c.n as u64, files.len() as u64 - 1]);
        self.0
            .set(Known::new(Lib { paths: paths.leak(), files: files.leak(), cuts: cuts.leak() }));
    }
}
impl Known {
    /// The first thread to be done is right: then all have the same.
    fn once<T>(at: &ToldRef<T>, f: impl FnOnce() -> T) -> &'static T {
        at.get().unwrap_or_else(|| at.get_or_set(Box::leak(Box::new(f()))))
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
    /// Files of modules that were looked for and are not there: with them the crate would be another one, or wrong.
    pub absent: Mutex<Vec<String>>,
    /// The same of the other crates of a project, `old` has only those of the library.
    pub others: Phase<Vec<crate::shared::One<Libs>>>,
    /// The same by the window of their crate, in that order, and this one once it is done.
    pub by_crate: Phase<Vec<(u16, crate::shared::One<Libs>)>>,
    /// Those of this crate, sorted by `base`. `late`: of files that macros name.
    pub cuts: Phase<Vec<&'static Cut>>,
    pub late: Mutex<Vec<&'static Cut>>,
    /// Where the files go that macros name, one after the other.
    room: Mutex<Room>,
    dirs: Mutex<HashMap<ModId, Dir>>,
    /// Modules whose files a macro named, for `order`, which takes them from here.
    pub named: Mutex<Vec<(ModId, &'static Cut)>>,
    /// By the place of the name: module, first token and end.
    pub placed: Mutex<HashMap<u64, (ModId, u32, u32)>>,
    /// Those found there again in this round.
    pub reused: Mutex<Vec<(u32, u32)>>,
    /// Are bodies read by now? What earlier goes found.
    fixed: std::sync::atomic::AtomicBool,
    /// An image is made, which must have all files that bodies ask for.
    pub kept: Told<bool>,
    pub known: SetOnce<Vec<String>>,
    /// Once this much text is taken, the crate is a large one.
    large: Told<usize>,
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
            crate::limits::is_full("too much source text");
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
        let least = if taken > g.files.large.peek() && taken < X0 as usize / 2 {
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
            will_fill(g.src.memory().cut(s, n), n);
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
            will_fill(g.toks.behind(t).memory(), n * 4);
        }
    }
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
pub fn again(g: &G, old: &'static Cut, text: &[u8]) -> Result<&'static Cut, CompileError> {
    let s = crate::shared::take_text(text.len() + PAD);
    g.put_text(s, text);
    let (s, p) = head(g, s, s + text.len());
    let f = old.file;
    let e = s + text.len() - (text.len() - text.strip_prefix(b"\xef\xbb\xbf").unwrap_or(text).len());
    let file: &'static File = Box::leak(Box::new(File {
        dir: f.dir.clone(),
        rel: f.rel,
        up: f.up,
        deep: f.deep,
        at: f.at,
        inc: f.inc,
        by: f.by,
        ..File::old(f.path, s, e, f.rank.load(Relaxed))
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
        self.inc.is_none() && self.by == 0 && !self.path.starts_with('<')
    }
    /// One of an image, or the start of another one: nothing is known of its place.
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
            inc: None,
            by: 0,
        }
    }
}
impl Files {
    /// The root file has `len` bytes, and its place starts at `at`.
    pub fn new(at: crate::image::Free, len: usize) -> Files {
        let end = |at: usize| (at + len + PAD).next_multiple_of(crate::memory::PAGE);
        Files {
            by_crate: Default::default(),
            absent: Default::default(),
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
            kept: Told::new(false),
            known: SetOnce::new(vec![]),
            large: Told::new(usize::MAX),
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
        // None is before the first token. Pieces of the crates of a project lie in no order.
        let of = crate::shared::crate_of_piece(q.checked_sub(before as u32)?);
        if let Ok(i) = self.by_crate.binary_search_by_key(&of, |x| x.0) {
            let o = self.by_crate[i].1;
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
