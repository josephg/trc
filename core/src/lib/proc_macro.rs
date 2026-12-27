//! `proc_macro`: the public interface of rustc's, for macros that are programs of their own. Design:
//! docs/design/proc-macros.md. The other side is `pm.rs`.
//!  A frame is ten words, texts and tokens: `[MAGIC, kind, number of the call, texts, bytes of all texts, tokens,
//! tokens of the second stream, a, b, c]`, the length of each text, the texts filled up to whole words, a word per
//! token, and a span per token. Both sides put all texts that go either way into one table each, in the order in which
//! they are sent: so a number means the same text here and there. A word is `W_..` in its low three bits and above them
//! the number of a text, a character, or for brackets the delimiter and (`OPEN`) how far away the partner is. `CLOSE`
//! of brackets that cannot be seen says there what they are around, as long as nobody took the group out of its stream:
//! only then does the compiler know them. Spans: 0 to 2 are the sites, others number the tokens that this call was
//! given; the top bit says that in the source nothing is between the token and the next, which only `to_string` asks
//! for.
#![allow(clippy::new_without_default, clippy::should_implement_trait)]
use std::{
    cell::RefCell,
    collections::HashMap,
    ffi::CStr,
    fmt,
    rc::Rc,
    str::FromStr,
    sync::atomic::{AtomicI32, AtomicU32, Ordering::Relaxed},
};

pub const MAGIC: u32 = 0x6d70_7264;
pub const HEAD: usize = 10;
pub const W_IDENT: u32 = 0;
pub const W_RAW: u32 = 1;
pub const W_ALONE: u32 = 2;
pub const W_JOINT: u32 = 3;
pub const W_LIT: u32 = 4;
pub const W_OPEN: u32 = 5;
pub const W_CLOSE: u32 = 6;
/// Kinds of frames, to a macro: `a` says which one (text) and `b` whether it derives (0), is an attribute (1) or a call
/// (2), `c` how many seconds it has.
pub const CLOSE: u32 = 1 << 31;
pub const F_CALL: u32 = 1;
pub const F_LEXED: u32 = 2;
pub const F_PLACE: u32 = 3;
/// From it: the tokens; why it panicked; please lex this text; where is span `a`?
pub const F_DONE: u32 = 4;
pub const F_PANIC: u32 = 5;
pub const F_LEX: u32 = 6;
pub const F_ASK: u32 = 7;

#[derive(Default)]
struct Buf {
    t: Vec<u32>,
    s: Vec<u32>,
}
#[derive(Default)]
struct State {
    on: bool,
    input: i32,
    output: i32,
    call: u32,
    spans: Vec<(u32, u32, i8)>,
    texts: Vec<Rc<str>>,
    ids: HashMap<Rc<str>, u32>,
    sent: usize,
}
thread_local! { static STATE: RefCell<State> = RefCell::new(State::default()); }
impl State {
    /// The first token of a span.
    fn first(&self, s: u32) -> u32 {
        if s & MADE != 0 {
            self.spans[(s & !MADE) as usize].0
        } else {
            s & !WHOLE
        }
    }
    fn add(&mut self, t: &str) -> u32 {
        let r: Rc<str> = t.into();
        let i = self.texts.len() as u32;
        self.texts.push(r.clone());
        self.ids.entry(r).or_insert(i);
        i
    }
}
pub(crate) fn number(t: &str) -> u32 {
    STATE.with_borrow_mut(|s| if let Some(i) = s.ids.get(t) { *i } else { s.add(t) })
}
pub(crate) fn text(i: u32) -> Rc<str> {
    STATE.with_borrow(|s| s.texts[i as usize].clone())
}

// ---------------------------------------------------------------- the pipe
unsafe extern "C" {
    fn read(f: i32, p: *mut std::ffi::c_void, n: usize) -> isize;
    fn write(f: i32, p: *const std::ffi::c_void, n: usize) -> isize;
    fn fcntl(f: i32, c: i32, ...) -> i32;
    fn dup2(a: i32, b: i32) -> i32;
    fn open(p: *const std::ffi::c_char, f: i32, ...) -> i32;
    fn alarm(s: u32) -> u32;
    fn _exit(c: i32) -> !;
    fn getppid() -> i32;
    fn signal(s: i32, f: extern "C" fn(i32)) -> usize;
}
/// The compiler, and how many more seconds the present call may take.
static CALLER: AtomicI32 = AtomicI32::new(0);
static LEFT: AtomicU32 = AtomicU32::new(0);
/// The number of this call in the crate. `defmt` makes names of it, by way of the text of a span.
static CALL: AtomicU32 = AtomicU32::new(0);
/// Each second of a call: if the compiler is gone, nobody else would stop a macro that hangs.
extern "C" fn tick(_: i32) {
    unsafe {
        if getppid() != CALLER.load(Relaxed) || LEFT.fetch_sub(1, Relaxed) <= 1 {
            _exit(1)
        }
        alarm(1);
    }
}
const DUP: i32 = if cfg!(target_os = "linux") {
    1030
} else if cfg!(target_os = "macos") {
    67
} else {
    17
};
fn get(f: i32, b: &mut [u8]) {
    let mut n = 0;
    while n < b.len() {
        let r = unsafe { read(f, b[n..].as_mut_ptr().cast(), b.len() - n) };
        if r > 0 {
            n += r as usize;
        } else if r == 0 || std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted {
            unsafe { _exit(0) }
        }
    }
}
fn put(f: i32, b: &[u8]) {
    let mut n = 0;
    while n < b.len() {
        let r = unsafe { write(f, b[n..].as_ptr().cast(), b.len() - n) };
        if r > 0 {
            n += r as usize;
        } else if std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted {
            unsafe { _exit(0) }
        }
    }
}
struct Frame {
    kind: u32,
    new: u32,
    n: usize,
    args: [u32; 3],
    buf: Buf,
}
fn receive() -> Frame {
    let f = STATE.with_borrow(|s| s.input);
    let words =
        |b: &[u8]| -> Vec<u32> { b.chunks_exact(4).map(|w| u32::from_ne_bytes(w.try_into().unwrap())).collect() };
    let mut h = [0u8; HEAD * 4];
    get(f, &mut h);
    let h = words(&h);
    if h[0] != MAGIC {
        unsafe { _exit(3) }
    }
    let (nt, size, n) = (h[3] as usize * 4, h[4] as usize, (h[5] + h[6]) as usize * 4);
    let at = nt + size.next_multiple_of(4);
    let mut b = vec![0u8; at + 2 * n];
    get(f, &mut b);
    STATE.with_borrow_mut(|s| {
        s.call = h[2];
        let new = s.texts.len() as u32;
        let mut p = nt;
        for l in words(&b[..nt]) {
            let e = p + l as usize;
            let t = String::from_utf8_lossy(&b[p..e]);
            s.add(&t);
            p = e;
        }
        s.sent = s.texts.len();
        Frame {
            kind: h[1],
            new,
            n: h[5] as usize,
            args: [h[7], h[8], h[9]],
            buf: Buf { t: words(&b[at..at + n]), s: words(&b[at + n..]) },
        }
    })
}
fn send(kind: u32, b: &TokenStream, a: u32) {
    send_in(kind, b, [a, 0], 0)
}
/// `us`: microseconds in the macro.
fn send_in(kind: u32, b: &TokenStream, a: [u32; 2], us: u32) {
    STATE.with_borrow_mut(|s| {
        let new = &s.texts[s.sent..];
        let (t, sp) = b.words();
        let bytes: usize = new.iter().map(|t| t.len()).sum();
        let mut o: Vec<u8> = Vec::with_capacity(HEAD * 4 + new.len() * 4 + bytes + 4 + t.len() * 8);
        for w in [MAGIC, kind, s.call, new.len() as u32, bytes as u32, t.len() as u32, 0, a[0], a[1], us] {
            o.extend(w.to_ne_bytes());
        }
        for t in new {
            o.extend((t.len() as u32).to_ne_bytes());
        }
        for t in new {
            o.extend(t.as_bytes());
        }
        o.resize(o.len().next_multiple_of(4), 0);
        for w in t {
            o.extend(w.to_ne_bytes());
        }
        for w in sp {
            o.extend((s.first(*w & !CLOSE) | *w & CLOSE).to_ne_bytes());
        }
        put(s.output, &o);
        s.sent = s.texts.len();
    })
}
pub enum Run {
    One(fn(TokenStream) -> TokenStream),
    Two(fn(TokenStream, TokenStream) -> TokenStream),
    Any(Box<dyn Fn(TokenStream, TokenStream) -> TokenStream>),
}
/// Serves the calls for these macros until the compiler goes away.
pub fn run(l: &[(&str, Run)]) -> ! {
    // Macros may print, but not into the frames.
    let (i, o) = unsafe {
        let r = (fcntl(0, DUP, 10), fcntl(1, DUP, 10));
        dup2(open(c"/dev/null".as_ptr(), 0), 0);
        dup2(2, 1);
        r
    };
    const SIGALRM: i32 = 14;
    unsafe {
        CALLER.store(getppid(), Relaxed);
        signal(SIGALRM, tick);
    }
    STATE.with_borrow_mut(|s| {
        s.on = true;
        s.input = i;
        s.output = o;
    });
    std::panic::set_hook(Box::new(move |p| {
        let p = p.payload();
        let m = p
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| p.downcast_ref::<String>().cloned())
            .unwrap_or_default();
        STATE.with(|s| {
            if let Ok(mut s) = s.try_borrow_mut() {
                s.sent = s.texts.len();
                s.add(&m);
            }
        });
        if STATE.with(|s| s.try_borrow().is_ok()) {
            send(F_PANIC, &TokenStream::new(), 0);
        }
        unsafe { _exit(1) }
    }));
    loop {
        let f = receive();
        if f.kind != F_CALL {
            unsafe { _exit(3) }
        }
        let name = text(f.args[0]);
        let all = Rc::new(f.buf);
        let part = |s: usize, e: usize| TokenStream { b: Some(all.clone()), from: s, to: e };
        let (a, b) = (part(0, f.n), part(f.n, all.t.len()));
        let Some(m) = l.iter().find(|m| *m.0 == *name) else {
            panic!("there is no macro `{name}` in this program")
        };
        STATE.with_borrow_mut(|s| s.spans.clear());
        LEFT.store(f.args[2], Relaxed);
        CALL.store(f.args[1] >> 2, Relaxed);
        let start = std::time::Instant::now();
        unsafe {
            alarm(1);
        }
        let r = match &m.1 {
            Run::One(f) => f(b),
            Run::Two(f) => f(a, b),
            Run::Any(f) => f(a, b),
        };
        unsafe {
            alarm(0);
        }
        send_in(F_DONE, &r, [0; 2], start.elapsed().as_micros() as u32);
    }
}
/// How the compiler sees what macros there are without starting the program.
#[repr(C, align(16))]
pub struct Table<const N: usize>([u8; N]);
impl<const N: usize> Table<N> {
    pub const fn new(t: &str) -> Self {
        let (t, mut r, mut i) = (t.as_bytes(), [0; N], 0);
        while i < N {
            r[i] = t[i];
            i += 1;
        }
        Table(r)
    }
}
/// The `main` of a macro crate: `derive "Name" ["helper" ..] = path; attribute "name" = path; bang "name" = path;`
#[macro_export]
macro_rules! program {
    (@ derive $f:path) => { $crate::Run::One($f) };
    (@ bang $f:path) => { $crate::Run::One($f) };
    (@ attribute $f:path) => { $crate::Run::Two($f) };
    ($($kind:ident $name:literal $([$($h:literal)*])? = $f:path;)*) => {
        const MACROS_: &str = concat!("derust proc-macro 1\n",
            $(stringify!($kind), " ", $name, $($(" ", $h,)*)? "\n",)* "\0");
        #[used] static TABLE_: $crate::Table<{ MACROS_.len() }> = $crate::Table::new(MACROS_);
        fn main() { $crate::run(&[$(($name, $crate::program!(@ $kind $f)),)*]) }
    };
}
/// Is this called by a compiler?
pub fn is_available() -> bool {
    STATE.with_borrow(|s| s.on)
}

// ---------------------------------------------------------------- spans
#[derive(Clone, Copy)]
pub struct Span(pub(crate) u32);
/// Not of one token: from a bracket to its partner; or one in `State::spans`: first and last token, and whether only
/// the place before (-1) or behind (1) is meant.
const WHOLE: u32 = 1 << 29;
const MADE: u32 = 1 << 30;
/// File, text, line, column, last line, column after the end, where it is in the file.
type Place = (Rc<str>, Rc<str>, [u32; 6]);
impl Span {
    pub fn call_site() -> Span {
        Span(0)
    }
    pub fn mixed_site() -> Span {
        Span(1)
    }
    pub fn def_site() -> Span {
        Span(2)
    }
    // What names mean goes with these, a place alone is only for messages.
    pub fn resolved_at(&self, other: Span) -> Span {
        other
    }
    pub fn located_at(&self, _: Span) -> Span {
        *self
    }
    fn made(a: u32, b: u32, edge: i8) -> Span {
        STATE.with_borrow_mut(|s| {
            s.spans.push((a, b, edge));
            Span(MADE | s.spans.len() as u32 - 1)
        })
    }
    /// The first token, the last one (or `WHOLE`: the partner of the first), and `Span::made`'s `edge`.
    fn ends(self) -> (u32, u32, i8) {
        if self.0 & MADE != 0 {
            STATE.with_borrow(|s| s.spans[(self.0 & !MADE) as usize])
        } else {
            (self.0 & !WHOLE, self.0, 0)
        }
    }
    pub fn join(&self, b: Span) -> Option<Span> {
        let ((a, x, i), (y, b, j)) = (self.ends(), b.ends());
        if (a | y) < 3 && a != y {
            return None;
        }
        Some(if (a, x, i) == (y, b, j) {
            *self
        } else {
            Self::made(a.min(y), if a <= y { b } else { x }, 0)
        })
    }
    fn place(self) -> Option<Place> {
        if !is_available() {
            return None;
        }
        let (a, b, edge) = self.ends();
        send_in(F_ASK, &TokenStream::new(), [a, b], 0);
        let f = receive();
        if f.args[0] == 0 {
            return None;
        }
        let [l, c, m, d, s, e] = std::array::from_fn(|i| f.buf.t[i]);
        Some(match edge {
            0 => (text(f.new), text(f.new + 1), [l, c, m, d, s, e]),
            -1 => (text(f.new), "".into(), [l, c, l, c, s, s]),
            _ => (text(f.new), "".into(), [m, d, m, d, e, e]),
        })
    }
    pub fn source_text(&self) -> Option<String> {
        self.place().map(|p| p.1.to_string())
    }
    pub fn line(&self) -> usize {
        self.place().map_or(1, |p| p.2[0] as usize)
    }
    pub fn column(&self) -> usize {
        self.place().map_or(1, |p| p.2[1] as usize)
    }
    pub fn start(&self) -> Span {
        let (a, b, edge) = self.ends();
        Self::made(a, b, if edge != 0 { edge } else { -1 })
    }
    pub fn end(&self) -> Span {
        let (a, b, edge) = self.ends();
        Self::made(a, b, if edge != 0 { edge } else { 1 })
    }
    pub fn byte_range(&self) -> std::ops::Range<usize> {
        self.place().map_or(0..0, |p| p.2[4] as usize..p.2[5] as usize)
    }
    pub fn file(&self) -> String {
        self.place().map_or(String::new(), |p| p.0.to_string())
    }
    pub fn local_file(&self) -> Option<std::path::PathBuf> {
        self.place().map(|p| (*p.0).into())
    }
}
impl fmt::Debug for Span {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{1} bytes({0}..{0})", self.0, CALL.load(Relaxed))
    }
}

// ---------------------------------------------------------------- streams
/// Trees in the order of the source, brackets with what is between them: a part of an array that may have several
/// owners.
#[derive(Clone, Default)]
pub struct TokenStream {
    b: Option<Rc<Buf>>,
    from: usize,
    to: usize,
}
impl TokenStream {
    pub fn new() -> TokenStream {
        TokenStream::default()
    }
    pub fn is_empty(&self) -> bool {
        self.from == self.to
    }
    fn words(&self) -> (&[u32], &[u32]) {
        match &self.b {
            None => (&[], &[]),
            Some(b) => (&b.t[self.from..self.to], &b.s[self.from..self.to]),
        }
    }
    /// To write at its end.
    fn own(&mut self, more: usize) -> &mut Buf {
        let alone = self.from == 0
            && self
                .b
                .as_mut()
                .is_some_and(|b| b.t.len() == self.to && Rc::get_mut(b).is_some());
        if !alone {
            let (t, s) = self.words();
            let mut b = Buf { t: Vec::with_capacity(t.len() + more), s: Vec::with_capacity(t.len() + more) };
            b.t.extend(t);
            b.s.extend(s);
            self.b = Some(Rc::new(b));
        }
        self.from = 0;
        Rc::get_mut(self.b.as_mut().unwrap()).unwrap()
    }
    fn word(&mut self, t: u32, s: u32) {
        let b = self.own(16);
        b.t.push(t);
        b.s.push(s);
        self.to = b.t.len();
    }
    fn append(&mut self, o: &TokenStream) {
        if o.is_empty() {
            return;
        }
        if self.is_empty() {
            *self = o.clone();
            return;
        }
        let (t, s) = o.words();
        let b = self.own(t.len());
        b.t.extend(t);
        b.s.extend(s);
        self.to = b.t.len();
    }
    fn tree(&mut self, t: &TokenTree) {
        match t {
            TokenTree::Group(g) => {
                let (d, n) = ((g.d as u32) << 3, g.s.to - g.s.from + 1);
                self.word(W_OPEN | d | (n as u32) << 5, g.open.0);
                let (t, s) = g.s.words();
                let b = self.own(n);
                b.t.extend(t);
                b.s.extend(s);
                b.t.push(W_CLOSE | d);
                b.s.push(g.close.0);
                self.to = b.t.len();
            }
            TokenTree::Ident(i) => self.word(if i.raw { W_RAW } else { W_IDENT } | i.t << 3, i.s.0),
            TokenTree::Punct(p) => {
                self.word(if p.j == Spacing::Joint { W_JOINT } else { W_ALONE } | (p.c as u32) << 3, p.s.0)
            }
            TokenTree::Literal(l) => self.word(W_LIT | l.t << 3, l.s.0),
        }
    }
}
#[derive(Debug)]
pub struct LexError(String);
impl fmt::Display for LexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for LexError {}
impl FromStr for TokenStream {
    type Err = LexError;
    fn from_str(t: &str) -> Result<TokenStream, LexError> {
        if t.is_empty() {
            return Ok(TokenStream::new());
        }
        // Sent although it may be there already: the compiler takes the last one.
        STATE.with_borrow_mut(|s| s.add(t));
        send(F_LEX, &TokenStream::new(), 0);
        let f = receive();
        if f.args[0] == 0 {
            return Err(LexError(text(f.new).to_string()));
        }
        Ok(TokenStream { from: 0, to: f.buf.t.len(), b: Some(Rc::new(f.buf)) })
    }
}
impl From<TokenTree> for TokenStream {
    fn from(t: TokenTree) -> Self {
        let mut r = TokenStream::new();
        r.tree(&t);
        r
    }
}
impl Extend<TokenTree> for TokenStream {
    fn extend<I: IntoIterator<Item = TokenTree>>(&mut self, l: I) {
        for t in l {
            self.tree(&t);
        }
    }
}
impl Extend<TokenStream> for TokenStream {
    fn extend<I: IntoIterator<Item = TokenStream>>(&mut self, l: I) {
        for t in l {
            self.append(&t);
        }
    }
}
impl FromIterator<TokenTree> for TokenStream {
    fn from_iter<I: IntoIterator<Item = TokenTree>>(l: I) -> Self {
        let mut r = TokenStream::new();
        r.extend(l);
        r
    }
}
impl FromIterator<TokenStream> for TokenStream {
    fn from_iter<I: IntoIterator<Item = TokenStream>>(l: I) -> Self {
        let mut r = TokenStream::new();
        r.extend(l);
        r
    }
}
macro_rules! kinds { ($($t:ident)*) => { $(
    impl From<$t> for TokenTree { fn from(t: $t) -> Self { TokenTree::$t(t) } }
    impl Extend<$t> for TokenStream {
        fn extend<I: IntoIterator<Item = $t>>(&mut self, l: I) { for t in l { self.tree(&t.into()); } }
    }
    impl FromIterator<$t> for TokenStream {
        fn from_iter<I: IntoIterator<Item = $t>>(l: I) -> Self { let mut r = TokenStream::new(); r.extend(l); r }
    }
)* } }
kinds! { Group Ident Punct Literal }
impl fmt::Debug for TokenStream {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("TokenStream ")?;
        f.debug_list().entries(self.clone()).finish()
    }
}
impl fmt::Display for TokenStream {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (t, s) = self.words();
        show(t, s, f)
    }
}
/// The text of tokens as rustc writes it, with its line breaks if it is long.
fn show(t: &[u32], s: &[u32], f: &mut fmt::Formatter<'_>) -> fmt::Result {
    let mut l = vec![];
    parts(t, s, &mut l);
    f.write_str(&layout(&l))
}
/// What rustc's printer (`rustc_ast_pretty::pp`) lays out: a word; a space or, if what follows does not fit, a new line
/// so much further to the right; a group with its indentation, in which all spaces become lines (`true`) or only those
/// where it is needed.
enum Part {
    Word(String),
    Space(isize),
    Open(isize, bool),
    Close,
}
fn layout(l: &[Part]) -> String {
    const WIDTH: isize = 78;
    const LEAST: isize = 60;
    // How far it is from each space or group to the next space that is not in a group behind it. From the end: `next`
    // has that space for each depth.
    let mut size = vec![0; l.len()];
    let mut at: isize = l
        .iter()
        .map(|p| match p {
            Part::Word(w) => w.len() as isize,
            Part::Space(_) => 1,
            _ => 0,
        })
        .sum();
    let mut next = vec![at];
    let mut depth = 0;
    for (i, p) in l.iter().enumerate().rev() {
        match p {
            Part::Word(w) => at -= w.len() as isize,
            Part::Close => {
                depth += 1;
                let n = *next.last().unwrap();
                next.resize(depth + 1, n);
            }
            Part::Open(..) => {
                depth -= 1;
                next.truncate(depth + 1);
                size[i] = next[depth] - at;
            }
            Part::Space(_) => {
                at -= 1;
                size[i] = next[depth] - at;
                next[depth] = at;
            }
        }
    }
    let (mut o, mut left, mut indent, mut wait) = (String::new(), WIDTH, 0, 0);
    // The groups around, if they do not fit: the indentation outside, and the kind.
    let mut open: Vec<Option<(isize, bool)>> = vec![];
    for (p, size) in l.iter().zip(size) {
        match p {
            Part::Word(w) => {
                o.extend(std::iter::repeat_n(' ', wait as usize));
                wait = 0;
                o += w;
                left -= w.len() as isize;
            }
            Part::Open(by, all) => {
                if size > left {
                    open.push(Some((indent, *all)));
                    indent += by;
                } else {
                    open.push(None);
                }
            }
            Part::Close => {
                if let Some(Some(x)) = open.pop() {
                    indent = x.0;
                }
            }
            Part::Space(by) => {
                let fits = match open.last() {
                    Some(None) => true,
                    Some(Some((_, true))) => false,
                    _ => size <= left,
                };
                if fits {
                    wait += 1;
                    left -= 1;
                } else {
                    o.push('\n');
                    wait = indent + by;
                    left = (WIDTH - wait).max(LEAST);
                }
            }
        }
    }
    o
}
/// The parts of the text of tokens, with the spaces that rustc puts between them if it does not know those of the
/// source.
fn parts(t: &[u32], s: &[u32], o: &mut Vec<Part>) {
    let word = |o: &mut Vec<Part>, w: &str| o.push(Part::Word(w.into()));
    let mut i = 0;
    while i < t.len() {
        let (w, x) = (t[i], t[i] >> 3);
        match w & 7 {
            W_OPEN => {
                let d = (x & 3) as usize;
                let e = i + (w >> 5) as usize;
                let space = d == 1 && e > i + 1 && s[i] & CLOSE == 0;
                if d == 1 {
                    o.push(Part::Open(4, true));
                }
                word(o, ["(", "{", "[", ""][d]);
                if space {
                    o.push(Part::Space(0));
                }
                o.push(Part::Open(0, false));
                parts(&t[i + 1..e], &s[i + 1..e], o);
                o.push(Part::Close);
                if space {
                    o.push(Part::Space(-4));
                }
                word(o, [")", "}", "]", ""][d]);
                if d == 1 {
                    o.push(Part::Close);
                }
                i = e;
            }
            W_RAW => word(o, &format!("r#{}", text(x))),
            W_IDENT | W_LIT => word(o, &text(x)),
            _ => word(o, &char::from_u32(x).unwrap_or('?').to_string()),
        }
        i += 1;
        let Some(&n) = t.get(i) else { break };
        let is = |w: u32, c: char| w & 6 == W_ALONE && w >> 3 == c as u32;
        let punct = |w: u32| w & 6 == W_ALONE;
        // One that is not part of `..`.
        let more = |i: usize| t.get(i) == Some(&(W_JOINT | ('.' as u32) << 3));
        let dot = |i: usize| {
            is(t[i], '.') && !(i > 0 && more(i - 1)) && !(more(i) && t.get(i + 1).is_some_and(|w| is(*w, '.')))
        };
        let paren = n & 31 == W_OPEN;
        let name = |w: u32| matches!(w & 7, W_RAW | W_IDENT);
        let free = |w: u32| w & 7 == W_RAW || w & 7 == W_IDENT && !reserved(&text(w >> 3));
        let tight = s[i - 1] & CLOSE != 0 && !(name(w) && name(n))
            || w & 7 == W_JOINT
            || is(w, '\'')
            || is(w, '$') && n & 7 <= W_RAW
            || is(w, '#') && n & 31 == (W_OPEN | 2 << 3)
            || !punct(w) && (is(n, ',') || is(n, ';') || dot(i))
            || dot(i - 1) && !punct(n)
            || free(w) && is(n, '!') && !(n & 7 == W_JOINT && t.get(i + 1).is_some_and(|w| is(*w, '=')))
            || paren && (free(w) || w & 7 == W_IDENT && matches!(&*text(x), "fn" | "Self" | "pub"));
        if !tight {
            o.push(Part::Space(0));
        }
    }
}
fn reserved(t: &str) -> bool {
    matches!(
        t,
        "_" | "as"
            | "break"
            | "const"
            | "continue"
            | "crate"
            | "else"
            | "enum"
            | "extern"
            | "false"
            | "fn"
            | "for"
            | "if"
            | "impl"
            | "in"
            | "let"
            | "loop"
            | "match"
            | "mod"
            | "move"
            | "mut"
            | "pub"
            | "ref"
            | "return"
            | "self"
            | "Self"
            | "static"
            | "struct"
            | "super"
            | "trait"
            | "true"
            | "type"
            | "unsafe"
            | "use"
            | "where"
            | "while"
            | "abstract"
            | "become"
            | "box"
            | "do"
            | "final"
            | "macro"
            | "override"
            | "priv"
            | "typeof"
            | "unsized"
            | "virtual"
            | "yield"
            | "async"
            | "await"
            | "dyn"
            | "try"
            | "gen"
    )
}

pub mod token_stream {
    pub use super::TokenStream;
    use super::*;
    #[derive(Clone)]
    pub struct IntoIter(pub(super) super::TokenStream);
    impl Iterator for IntoIter {
        type Item = TokenTree;
        fn next(&mut self) -> Option<TokenTree> {
            let s = &mut self.0;
            if s.from == s.to {
                return None;
            }
            let b = s.b.as_ref().unwrap();
            let (w, sp, i) = (b.t[s.from], Span(b.s[s.from] & !CLOSE), s.from);
            let x = w >> 3;
            s.from += 1;
            Some(match w & 7 {
                W_OPEN => {
                    let e = i + (w >> 5) as usize;
                    s.from = e + 1;
                    let d = [Delimiter::Parenthesis, Delimiter::Brace, Delimiter::Bracket, Delimiter::None]
                        [(x & 3) as usize];
                    TokenTree::Group(Group {
                        d,
                        s: super::TokenStream { b: s.b.clone(), from: i + 1, to: e },
                        open: sp,
                        close: Span(b.s[e] & !CLOSE),
                    })
                }
                W_IDENT | W_RAW => TokenTree::Ident(Ident { t: x, raw: w & 7 == W_RAW, s: sp }),
                W_LIT => TokenTree::Literal(Literal { t: x, s: sp }),
                _ => TokenTree::Punct(Punct {
                    c: char::from_u32(x).unwrap_or('?'),
                    j: if w & 7 == W_JOINT {
                        Spacing::Joint
                    } else {
                        Spacing::Alone
                    },
                    s: sp,
                }),
            })
        }
    }
    impl IntoIterator for super::TokenStream {
        type Item = TokenTree;
        type IntoIter = IntoIter;
        fn into_iter(self) -> IntoIter {
            IntoIter(self)
        }
    }
}

// ---------------------------------------------------------------- trees
#[derive(Clone)]
pub enum TokenTree {
    Group(Group),
    Ident(Ident),
    Punct(Punct),
    Literal(Literal),
}
impl TokenTree {
    pub fn span(&self) -> Span {
        match self {
            TokenTree::Group(t) => t.span(),
            TokenTree::Ident(t) => t.s,
            TokenTree::Punct(t) => t.s,
            TokenTree::Literal(t) => t.s,
        }
    }
    pub fn set_span(&mut self, s: Span) {
        match self {
            TokenTree::Group(t) => t.set_span(s),
            TokenTree::Ident(t) => t.s = s,
            TokenTree::Punct(t) => t.s = s,
            TokenTree::Literal(t) => t.s = s,
        }
    }
}
impl fmt::Debug for TokenTree {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TokenTree::Group(t) => t.fmt(f),
            TokenTree::Ident(t) => t.fmt(f),
            TokenTree::Punct(t) => t.fmt(f),
            TokenTree::Literal(t) => t.fmt(f),
        }
    }
}
impl fmt::Display for TokenTree {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TokenTree::Group(t) => t.fmt(f),
            TokenTree::Ident(t) => t.fmt(f),
            TokenTree::Punct(t) => t.fmt(f),
            TokenTree::Literal(t) => t.fmt(f),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delimiter {
    Parenthesis,
    Brace,
    Bracket,
    None,
}
#[derive(Clone)]
pub struct Group {
    pub(crate) d: Delimiter,
    pub(crate) s: TokenStream,
    pub(crate) open: Span,
    pub(crate) close: Span,
}
impl Group {
    pub fn new(d: Delimiter, s: TokenStream) -> Group {
        Group { d, s, open: Span(0), close: Span(0) }
    }
    pub fn delimiter(&self) -> Delimiter {
        self.d
    }
    pub fn stream(&self) -> TokenStream {
        self.s.clone()
    }
    pub fn span(&self) -> Span {
        if self.open.0 == self.close.0 {
            self.open
        } else {
            Span(self.open.0 | WHOLE)
        }
    }
    pub fn span_open(&self) -> Span {
        self.open
    }
    pub fn span_close(&self) -> Span {
        self.close
    }
    pub fn set_span(&mut self, s: Span) {
        (self.open, self.close) = (s, s);
    }
}
impl fmt::Display for Group {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        TokenStream::from(TokenTree::from(self.clone())).fmt(f)
    }
}
impl fmt::Debug for Group {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Group")
            .field("delimiter", &self.d)
            .field("stream", &self.s)
            .field("span", &self.span())
            .finish()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spacing {
    Joint,
    Alone,
}
#[derive(Clone)]
pub struct Punct {
    c: char,
    j: Spacing,
    s: Span,
}
impl Punct {
    pub fn new(c: char, j: Spacing) -> Punct {
        if !"=<>!~+-*/%^&|@.,;:#$?'".contains(c) {
            panic!("unsupported character `{c:?}`");
        }
        Punct { c, j, s: Span(0) }
    }
    pub fn as_char(&self) -> char {
        self.c
    }
    pub fn spacing(&self) -> Spacing {
        self.j
    }
    pub fn span(&self) -> Span {
        self.s
    }
    pub fn set_span(&mut self, s: Span) {
        self.s = s;
    }
}
impl PartialEq<char> for Punct {
    fn eq(&self, c: &char) -> bool {
        self.c == *c
    }
}
impl PartialEq<Punct> for char {
    fn eq(&self, p: &Punct) -> bool {
        *self == p.c
    }
}
impl fmt::Display for Punct {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.c)
    }
}
impl fmt::Debug for Punct {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Punct")
            .field("ch", &self.c)
            .field("spacing", &self.j)
            .field("span", &self.s)
            .finish()
    }
}

#[derive(Clone)]
pub struct Ident {
    pub(crate) t: u32,
    pub(crate) raw: bool,
    pub(crate) s: Span,
}
impl Ident {
    // The compiler looks at it again.
    fn make(t: &str, raw: bool, s: Span) -> Ident {
        let mut c = t.chars();
        if !c.next().is_some_and(|c| c == '_' || c.is_alphabetic())
            || !c.all(|c| c == '_' || c.is_alphanumeric() || !c.is_ascii())
        {
            panic!("`{t:?}` is not a valid identifier");
        }
        if raw && matches!(t, "_" | "crate" | "self" | "super" | "Self") {
            panic!("`{t}` cannot be a raw identifier");
        }
        Ident { t: number(t), raw, s }
    }
    pub fn new(t: &str, s: Span) -> Ident {
        Self::make(t, false, s)
    }
    pub fn new_raw(t: &str, s: Span) -> Ident {
        Self::make(t, true, s)
    }
    pub fn span(&self) -> Span {
        self.s
    }
    pub fn set_span(&mut self, s: Span) {
        self.s = s;
    }
}
impl fmt::Display for Ident {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.raw {
            f.write_str("r#")?;
        }
        f.write_str(&text(self.t))
    }
}
impl fmt::Debug for Ident {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Ident")
            .field("ident", &self.to_string())
            .field("span", &self.s)
            .finish()
    }
}

#[derive(Clone)]
pub struct Literal {
    pub(crate) t: u32,
    pub(crate) s: Span,
}
macro_rules! numbers { ($($t:ident $a:ident $b:ident)*) => { $(
    pub fn $a(n: $t) -> Literal { Self::make(&format!("{n}{}", stringify!($t))) }
    pub fn $b(n: $t) -> Literal { Self::make(&n.to_string()) }
)* } }
impl Literal {
    fn make(t: &str) -> Literal {
        Literal { t: number(t), s: Span(0) }
    }
    numbers! { u8 u8_suffixed u8_unsuffixed u16 u16_suffixed u16_unsuffixed
    u32 u32_suffixed u32_unsuffixed u64 u64_suffixed u64_unsuffixed u128 u128_suffixed u128_unsuffixed
    usize usize_suffixed usize_unsuffixed
        i8 i8_suffixed i8_unsuffixed i16 i16_suffixed i16_unsuffixed i32 i32_suffixed i32_unsuffixed
        i64 i64_suffixed i64_unsuffixed i128 i128_suffixed i128_unsuffixed isize isize_suffixed isize_unsuffixed }
    fn float(finite: bool, t: String, suffix: &str) -> Literal {
        if !finite {
            panic!("Invalid float literal {t}");
        }
        Self::make(&if suffix.is_empty() && !t.contains('.') {
            t + ".0"
        } else {
            t + suffix
        })
    }
    pub fn f32_unsuffixed(n: f32) -> Literal {
        Self::float(n.is_finite(), n.to_string(), "")
    }
    pub fn f32_suffixed(n: f32) -> Literal {
        Self::float(n.is_finite(), n.to_string(), "f32")
    }
    pub fn f64_unsuffixed(n: f64) -> Literal {
        Self::float(n.is_finite(), n.to_string(), "")
    }
    pub fn f64_suffixed(n: f64) -> Literal {
        Self::float(n.is_finite(), n.to_string(), "f64")
    }
    pub fn string(t: &str) -> Literal {
        let mut o = String::from("\"");
        for c in t.chars() {
            if c == '\'' {
                o.push(c);
            } else {
                o.extend(c.escape_debug());
            }
        }
        o.push('"');
        Self::make(&o)
    }
    pub fn character(c: char) -> Literal {
        let mut o = String::from("'");
        if c == '"' {
            o.push(c);
        } else {
            o.extend(c.escape_debug());
        }
        o.push('\'');
        Self::make(&o)
    }
    fn bytes(b: &[u8], open: &str, close: char, other: u8) -> Literal {
        let mut o = String::from(open);
        for c in b {
            if *c == other {
                o.push(other as char);
            } else {
                o.extend(std::ascii::escape_default(*c).map(|c| c as char));
            }
        }
        o.push(close);
        Self::make(&o)
    }
    pub fn byte_character(b: u8) -> Literal {
        Self::bytes(&[b], "b'", '\'', b'"')
    }
    pub fn byte_string(b: &[u8]) -> Literal {
        Self::bytes(b, "b\"", '"', b'\'')
    }
    pub fn c_string(t: &CStr) -> Literal {
        Self::bytes(t.to_bytes(), "c\"", '"', b'\'')
    }
    pub fn span(&self) -> Span {
        self.s
    }
    pub fn set_span(&mut self, s: Span) {
        self.s = s;
    }
    pub fn subspan<R: std::ops::RangeBounds<usize>>(&self, _: R) -> Option<Span> {
        None
    }
}
impl FromStr for Literal {
    type Err = LexError;
    fn from_str(t: &str) -> Result<Literal, LexError> {
        let l: Vec<TokenTree> = TokenStream::from_str(t)?.into_iter().collect();
        // Nothing around it, and a `-` only in front of a number.
        match &l[..] {
            [TokenTree::Literal(x)] if text(x.t).len() == t.len() => Ok(Literal { t: x.t, s: Span(0) }),
            [TokenTree::Punct(p), TokenTree::Literal(x)]
                if p.c == '-'
                    && text(x.t).starts_with(|c: char| c.is_ascii_digit())
                    && text(x.t).len() + 1 == t.len() =>
            {
                Ok(Self::make(t))
            }
            _ => Err(LexError("not a literal".into())),
        }
    }
}
impl fmt::Display for Literal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&text(self.t))
    }
}
impl fmt::Debug for Literal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Literal")
            .field("text", &&*text(self.t))
            .field("span", &self.s)
            .finish()
    }
}
