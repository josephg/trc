//! Text to tokens. A token holds no position: those stand beside, in `lines`. An opening bracket knows how far
//! away its closing one is, so equal pieces of code are equal arrays wherever they stand.
use derust_facts::Slots;
use std::{
    collections::HashMap,
    hash::{BuildHasherDefault, Hash, Hasher},
    sync::Mutex,
};

#[derive(Default, Clone, Copy)]
pub struct Fx(u64);
impl Hasher for Fx {
    fn write(&mut self, b: &[u8]) {
        for c in b.chunks(8) {
            let mut w = [0; 8];
            w[..c.len()].copy_from_slice(c);
            self.write_u64(u64::from_le_bytes(w) ^ c.len() as u64)
        }
    }
    fn write_u8(&mut self, x: u8) {
        self.write_u64(x as u64)
    }
    fn write_u32(&mut self, x: u32) {
        self.write_u64(x as u64)
    }
    fn write_u64(&mut self, x: u64) {
        self.0 = (self.0.rotate_left(5) ^ x).wrapping_mul(0x517c_c1b7_2722_0a95)
    }
    fn write_usize(&mut self, x: usize) {
        self.write_u64(x as u64)
    }
    fn finish(&self) -> u64 {
        self.0 ^ (self.0 >> 29)
    }
}
pub type Map<K, V> = HashMap<K, V, BuildHasherDefault<Fx>>;
pub type Set<K> = std::collections::HashSet<K, BuildHasherDefault<Fx>>;
pub fn fx<T: Hash>(t: T) -> u64 {
    let mut h = Fx(0);
    t.hash(&mut h);
    h.finish()
}
/// The same in every process: made from text only.
pub fn text_hash(h: u64, s: &str) -> u64 {
    let h = s
        .bytes()
        .fold(h ^ 0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    (h ^ h >> 32).wrapping_mul(0xd6e8_feb8_6659_fd93)
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Sym(pub u32);
struct SymText {
    text: Box<str>,
    hash: u64,
}
/// Names and literals, each once. `uses` counts files; it is only kept once there are edits.
pub struct Symbols {
    texts: Slots<SymText>,
    shards: [Mutex<Map<Box<str>, Sym>>; 16],
    uses: Vec<u32>,
    zero: Vec<Sym>,
}

macro_rules! keywords { ($($id:ident $text:expr;)*) => {
    #[allow(non_camel_case_types, clippy::upper_case_acronyms)] #[repr(u32)] enum Nr { $($id),* , COUNT }
    #[allow(dead_code)] pub mod kw {
        use super::{Nr, Sym}; $(pub const $id: Sym = Sym(Nr::$id as u32);)* pub const COUNT: u32 = Nr::COUNT as u32;
    }
    const WORDS: &[&str] = &[$($text),*];
} }
keywords! {
    NONE "";
    CRATE "crate";
    SELF "self";
    SUPER "super";
    SELF_TY "Self";
    UNDERSCORE "_";
    FN "fn";
    STRUCT "struct";
    ENUM "enum";
    UNION "union";
    TRAIT "trait";
    IMPL "impl";
    MOD "mod";
    USE "use";
    CONST "const";
    STATIC "static";
    TYPE "type";
    EXTERN "extern";
    PUB "pub";
    UNSAFE "unsafe";
    ASYNC "async";
    DEFAULT "default";
    SAFE "safe";
    MACRO_RULES "macro_rules";
    WHERE "where";
    FOR "for";
    AS "as";
    MUT "mut";
    DYN "dyn";
    IN "in";
    IF "if";
    ELSE "else";
    MATCH "match";
    LOOP "loop";
    WHILE "while";
    LET "let";
    REF "ref";
    RETURN "return";
    BREAK "break";
    CONTINUE "continue";
    MOVE "move";
    AWAIT "await";
    TRUE "true";
    FALSE "false";
    YIELD "yield";
    AUTO "auto";
    RAW "raw";
    CFG "cfg";
    CFG_ATTR "cfg_attr";
    DERIVE "derive";
    PATH "path";
    MACRO_USE "macro_use";
    MACRO_EXPORT "macro_export";
    NOT "not";
    ALL "all";
    ANY "any";
    CORE "core";
    LINE "line";
    ENV "env";
    OPTION_ENV "option_env";
    INCLUDE_STR "include_str";
    INCLUDE_BYTES "include_bytes";
    THREAD_LOCAL "thread_local";
    STD "std";
    ALLOC "alloc";
    MAIN "main";
    CLONE "Clone";
    COPY "Copy";
    DEBUG "Debug";
    DEFAULT_TR "Default";
    EQ "Eq";
    HASH "Hash";
    ORD "Ord";
    PARTIAL_EQ "PartialEq";
    PARTIAL_ORD "PartialOrd";
    IDENT "ident";
    TY "ty";
    EXPR "expr";
    EXPR_2021 "expr_2021";
    TT "tt";
    ITEM "item";
    VIS "vis";
    LITERAL "literal";
    LIFETIME "lifetime";
    BLOCK "block";
    META "meta";
    PAT "pat";
    PAT_PARAM "pat_param";
    STMT "stmt";
}

impl Default for Symbols {
    fn default() -> Self {
        Self::new()
    }
}
impl Symbols {
    pub fn new() -> Self {
        let s = Symbols { texts: Slots::default(), shards: Default::default(), uses: vec![], zero: vec![] };
        for (i, w) in WORDS.iter().enumerate() {
            assert_eq!(s.intern(w), Sym(i as u32));
        }
        s
    }
    pub fn intern(&self, t: &str) -> Sym {
        let hash = text_hash(0, t);
        let mut m = self.shards[(hash >> 60) as usize].lock().unwrap();
        if let Some(&s) = m.get(t) {
            return s;
        }
        let s = Sym(self.texts.add(SymText { text: t.into(), hash }).slot());
        m.insert(t.into(), s);
        s
    }
    /// Tokens and `Def` pack symbols into bits, so nobody can tell whether one was kept too long.
    fn get(&self, s: Sym) -> &SymText {
        let number = self.texts.number_at(s.0).expect("a symbol that was given up");
        self.texts.get(number).unwrap()
    }
    pub fn text(&self, s: Sym) -> &str {
        &self.get(s).text
    }
    pub fn hash(&self, s: Sym) -> u64 {
        self.get(s).hash
    }
    pub fn live(&self) -> usize {
        self.texts.len()
    }

    // Freeing. A file holds each of its symbols once. What reaches zero goes when no old result is left (`sweep`).
    pub fn hold(&mut self, syms: &[Sym]) {
        for s in syms {
            let i = s.0 as usize;
            if self.uses.len() <= i {
                self.uses.resize(i + 1, 0)
            }
            self.uses[i] += 1;
        }
    }
    pub fn release(&mut self, syms: &[Sym]) {
        for s in syms {
            let u = &mut self.uses[s.0 as usize];
            *u -= 1;
            if *u == 0 {
                self.zero.push(*s)
            }
        }
    }
    /// Once, when counting begins and all who hold some have said so.
    pub fn find_unused(&mut self) {
        let high = self.texts.end();
        self.uses.resize(high as usize, 0);
        self.zero = (kw::COUNT..high).filter(|s| self.uses[*s as usize] == 0).map(Sym).collect()
    }
    pub fn sweep(&mut self) {
        for s in std::mem::take(&mut self.zero) {
            if self.uses[s.0 as usize] > 0 || s.0 < kw::COUNT {
                continue;
            }
            if let Some(t) = self.texts.number_at(s.0).and_then(|number| self.texts.take(number)) {
                self.shards[(t.hash >> 60) as usize].get_mut().unwrap().remove(&t.text);
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum T {
    Ident,
    Lifetime,
    Num,
    Str,
    Char,
    Punct,
    Open,
    Close,
}
/// `val`: the symbol; for brackets the distance to the partner. `ch`: the character of a punct or bracket.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Token {
    pub t: T,
    pub ch: u8,
    pub joint: bool,
    pub val: u32,
}
impl Token {
    pub fn ident(s: Sym) -> Token {
        Token { t: T::Ident, ch: 0, joint: false, val: s.0 }
    }
    pub fn punct(c: u8, joint: bool) -> Token {
        Token { t: T::Punct, ch: c, joint, val: 0 }
    }
    #[inline]
    pub fn is(&self, c: u8) -> bool {
        self.t == T::Punct && self.ch == c
    }
    #[inline]
    pub fn open(&self, c: u8) -> bool {
        self.t == T::Open && self.ch == c
    }
    #[inline]
    pub fn kw(&self, s: Sym) -> bool {
        self.t == T::Ident && self.val == s.0
    }
    pub fn sym(&self) -> Option<Sym> {
        (self.t == T::Ident).then_some(Sym(self.val))
    }
    pub fn has_sym(&self) -> bool {
        matches!(self.t, T::Ident | T::Lifetime | T::Num | T::Str | T::Char)
    }
}
pub fn hash_tokens(toks: &[Token], syms: &Symbols) -> u64 {
    toks.iter().fold(0, |h, t| {
        fx((
            h,
            t.t as u8,
            t.ch,
            if t.has_sym() {
                syms.hash(Sym(t.val))
            } else {
                t.val as u64
            },
        ))
    })
}

/// `Err`: the line at which the brackets do not match.
pub fn lex(src: &str, syms: &Symbols) -> Result<(Vec<Token>, Vec<u32>), u32> {
    let b = src.as_bytes();
    let (mut toks, mut lines) = (Vec::with_capacity(b.len() / 5), Vec::with_capacity(b.len() / 5));
    let (mut i, mut line) = (0, 1u32);
    let mut stack: Vec<usize> = vec![];
    let word = |c: u8| c.is_ascii_alphanumeric() || c == b'_' || c >= 0x80;
    let get = |i: usize| b.get(i).copied().unwrap_or(0);
    // a file says the same few words again and again; the table for all is behind locks
    let mut recent = vec![("", kw::NONE); 1024];
    let mut sym = |t, a: usize, z: usize| {
        let text = &src[a..z];
        let r = &mut recent[(fx(text.as_bytes()) >> 54) as usize];
        if r.0 != text {
            *r = (text, syms.intern(text))
        }
        Token { t, ch: 0, joint: false, val: r.1 .0 }
    };
    if src.starts_with("#!") && !src.starts_with("#![") {
        while i < b.len() && b[i] != b'\n' {
            i += 1
        }
    }
    while i < b.len() {
        let (c, at) = (b[i], line);
        let quoted = |mut j: usize, q: u8, line: &mut u32| {
            while j < b.len() && b[j] != q {
                if b[j] == b'\\' {
                    j += 1;
                    if get(j) == b'\n' {
                        *line += 1
                    }
                } else if b[j] == b'\n' {
                    *line += 1
                }
                j += 1
            }
            (j + 1).min(b.len())
        };
        let tok = match c {
            b'\n' => {
                line += 1;
                i += 1;
                continue;
            }
            b' ' | b'\t' | b'\r' => {
                i += 1;
                continue;
            }
            b'/' if get(i + 1) == b'/' => {
                while i < b.len() && b[i] != b'\n' {
                    i += 1
                }
                continue;
            }
            b'/' if get(i + 1) == b'*' => {
                let mut depth = 1;
                i += 2;
                while i < b.len() && depth > 0 {
                    match (b[i], get(i + 1)) {
                        (b'/', b'*') => {
                            depth += 1;
                            i += 2
                        }
                        (b'*', b'/') => {
                            depth -= 1;
                            i += 2
                        }
                        (c, _) => {
                            if c == b'\n' {
                                line += 1
                            }
                            i += 1
                        }
                    }
                }
                continue;
            }
            _ if word(c) => {
                let mut j = i;
                while j < b.len() && word(b[j]) {
                    j += 1
                }
                let prefix = &b[i..j];
                if c.is_ascii_digit() {
                    loop {
                        if get(j) == b'.'
                            && get(j + 1).is_ascii_digit()
                            && !b[i..j].contains(&b'.')
                            && !toks.last().is_some_and(|t: &Token| t.is(b'.'))
                        {
                            j += 1
                        } else if matches!(get(j), b'+' | b'-')
                            && matches!(b[j - 1], b'e' | b'E')
                            && !b[i..j].starts_with(b"0x")
                        {
                            j += 1
                        } else if word(get(j)) {
                            j += 1
                        } else {
                            break;
                        }
                    }
                    if get(j) == b'.' && !(get(j + 1) == b'.' || word(get(j + 1))) && !b[i..j].contains(&b'.') {
                        j += 1
                    }
                    let t = sym(T::Num, i, j);
                    i = j;
                    t
                } else if matches!(prefix, b"r" | b"br" | b"cr")
                    && (get(j) == b'"' || get(j) == b'#' && matches!(get(j + 1), b'"' | b'#'))
                {
                    let mut n = 0;
                    while get(j) == b'#' {
                        n += 1;
                        j += 1
                    }
                    j += 1;
                    while j < b.len()
                        && !(b[j] == b'"' && b[j + 1..].iter().take(n).filter(|c| **c == b'#').count() == n)
                    {
                        if b[j] == b'\n' {
                            line += 1
                        }
                        j += 1
                    }
                    j = (j + 1 + n).min(b.len());
                    let t = sym(T::Str, i, j);
                    i = j;
                    t
                } else if matches!(prefix, b"b" | b"c") && get(j) == b'"' {
                    j = quoted(j + 1, b'"', &mut line);
                    let t = sym(T::Str, i, j);
                    i = j;
                    t
                } else if prefix == b"b" && get(j) == b'\'' {
                    j = quoted(j + 1, b'\'', &mut line);
                    let t = sym(T::Char, i, j);
                    i = j;
                    t
                } else if prefix == b"r" && get(j) == b'#' && word(get(j + 1)) {
                    let a = j + 1;
                    j = a;
                    while j < b.len() && word(b[j]) {
                        j += 1
                    }
                    let t = sym(T::Ident, a, j);
                    i = j;
                    t
                } else {
                    let t = sym(T::Ident, i, j);
                    i = j;
                    t
                }
            }
            b'"' => {
                let j = quoted(i + 1, b'"', &mut line);
                let t = sym(T::Str, i, j);
                i = j;
                t
            }
            b'\'' => {
                // 'a' is a character, 'a a lifetime
                let width = src[i + 1..].chars().next().map_or(1, |c| c.len_utf8());
                if get(i + 1) != b'\\' && get(i + 1 + width) != b'\'' && word(get(i + 1)) {
                    let mut j = i + 1;
                    while j < b.len() && word(b[j]) {
                        j += 1
                    }
                    let t = sym(T::Lifetime, i, j);
                    i = j;
                    t
                } else {
                    let j = quoted(i + 1, b'\'', &mut line);
                    let t = sym(T::Char, i, j);
                    i = j;
                    t
                }
            }
            b'(' | b'[' | b'{' => {
                i += 1;
                stack.push(toks.len());
                Token { t: T::Open, ch: c, joint: false, val: 0 }
            }
            b')' | b']' | b'}' => {
                i += 1;
                let Some(o) = stack.pop() else { return Err(line) };
                if !matches!((toks[o].ch, c), (b'(', b')') | (b'[', b']') | (b'{', b'}')) {
                    return Err(line);
                }
                let d = (toks.len() - o) as u32;
                toks[o].val = d;
                Token { t: T::Close, ch: c, joint: false, val: d }
            }
            _ => {
                i += 1;
                Token::punct(
                    c,
                    matches!(
                        get(i),
                        b'!' | b'%' | b'&' | b'*' | b'+' | b'-' | b'.' | b'/' | b':' | b'<' | b'=' | b'>' | b'^' | b'|'
                    ) && !(get(i) == b'/' && matches!(get(i + 1), b'/' | b'*')),
                )
            }
        };
        toks.push(tok);
        lines.push(at);
    }
    if let Some(&o) = stack.last() {
        return Err(lines[o]);
    }
    Ok((toks, lines))
}
/// After tokens were put together from pieces: brackets find their partners again. `false`: they do not match.
pub fn pair(toks: &mut [Token]) -> bool {
    let mut stack = vec![];
    for i in 0..toks.len() {
        match toks[i].t {
            T::Open => stack.push(i),
            T::Close => {
                let Some(o) = stack.pop() else { return false };
                let d = (i - o) as u32;
                toks[o].val = d;
                toks[i].val = d
            }
            _ => {}
        }
    }
    stack.is_empty()
}
