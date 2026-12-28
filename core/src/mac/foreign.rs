//! Macros that are programs of their own (pm.rs): what they are given, and what becomes of their answer.
use super::*;

impl G {
    /// Where among the tokens `l`, which a macro made of the item at `p`, items of the same kind and name begin: of
    /// several a `cfg` leaves out all but one.
    #[cold]
    fn same_items(&self, mut p: u32, l: &[u32]) -> Vec<usize> {
        let kind = |t: u32| {
            matches!(t.kind(), k::KW | k::IDENT) && matches!(t.payload(), s::STRUCT | s::ENUM | s::UNION | s::FN)
        };
        while !kind(self.tok(p)) {
            if self.tok(p).kind() == k::EOF {
                return vec![];
            }
            p += if opens(self.tok(p)) { self.tok(p).payload() } else { 0 } + 1;
        }
        let what = [self.tok(p), self.tok(p + 1)];
        let (mut i, mut begin, mut found) = (0, 0, vec![]);
        while i + 1 < l.len() {
            if l[i..i + 2] == what {
                found.push(begin);
            }
            let t = l[i];
            i += if opens(t) { t.payload() } else { 0 } as usize + 1;
            if t.kind() == k::LC || t.kind() == k::SEMI {
                begin = i;
            }
        }
        found
    }
}

impl X<'_> {
    #[cold]
    pub(super) fn bang(&mut self, m: &Macro, call: u32, open: u32) -> (u32, u32) {
        if m.native != Native::Bang {
            fail(
                call,
                format!(
                    "expected macro, found {} `{}`",
                    if m.native == Native::Derive {
                        "derive macro"
                    } else {
                        "attribute macro"
                    },
                    self.g.name(m.name)
                ),
            );
        }
        let l: Vec<u32> = (open + 1..open + self.g.tok(open).payload()).collect();
        self.foreign(m, call, &[], &l, None)
    }
    /// What the program of `m` makes of the tokens at `a` (arguments of an attribute) and `b`: the first token of the
    /// expansion and its end. `front`: an item, and attributes of it that are to be before what the macro makes of it.
    pub fn foreign(&mut self, m: &Macro, call: u32, a: &[u32], b: &[u32], front: Option<(u32, &[u32])>) -> (u32, u32) {
        if self.depth >= self.g.limit() {
            fail(call, format!("recursion limit reached while expanding `{}`", self.g.name(m.name)));
        }
        let r = crate::pm::call(self.g, m, call, a, b, self.place(call), self.first);
        self.begin(call, DefinedIn::Items, BodyOf::NO_TEXT, &[None]);
        let (front, before) = front.map_or((&[][..], vec![]), |(p, l)| (l, self.g.same_items(p, &r.t)));
        self.need((r.t.len() + front.len() * before.len()) as u32);
        for (i, (t, s)) in r.t.iter().zip(&r.s).enumerate() {
            if before.contains(&i) {
                for (j, q) in front.iter().enumerate() {
                    let mut t = self.g.tok(*q);
                    // In a `cfg_attr` there is more between the brackets.
                    if opens(t) {
                        t = t.kind() | (front.iter().position(|x| *x == q + t.payload()).unwrap() - j << 6) as u32;
                    }
                    self.set(
                        self.pos,
                        t,
                        crate::pm::side(
                            self.g,
                            call,
                            Context(self.start),
                            front,
                            &[],
                            crate::pm::Site { at: crate::pm::SITES + j as u32, is_raw: false },
                        ),
                    );
                    self.pos += 1;
                }
            }
            self.set(self.pos, *t, crate::pm::side(self.g, call, Context(self.start), a, b, *s));
            self.pos += 1;
        }
        crate::pm::note_edition(self.g, m, self.start, self.pos, call);
        self.done(1)
    }
    /// The comments that document something among the tokens at `first..end`: the token behind, and where the six
    /// tokens of an attribute that says the same are.
    pub fn docs(&mut self, first: u32, end: u32) -> Vec<(u32, u32)> {
        let g = self.g;
        // In expansions they are attributes already.
        let Some(c) = g.cut(first).filter(|_| first < X0) else {
            return vec![];
        };
        let mut s = if first == c.base {
            c.s
        } else {
            g.offset(first - 1) + g.raw_len(first - 1)
        };
        let e = g.offset(end - 1);
        let mark = |t: &[u8]| {
            t.starts_with(b"///") && t.get(3) != Some(&b'/')
                || t.starts_with(b"/**") && !matches!(t.get(3), Some(b'*' | b'/'))
        };
        if !g.src[s..e].windows(4).any(mark) {
            return vec![];
        }
        let mut l = vec![];
        self.begin(first, DefinedIn::Items, BodyOf::NO_TEXT, &[None]);
        for q in first..end {
            let e = g.offset(q);
            while s < e {
                let t = &g.src[s..e];
                if !t.starts_with(b"//") && !t.starts_with(b"/*") {
                    s += 1;
                    continue;
                }
                let mut n = 0;
                if t[1] == b'/' {
                    n = t.iter().position(|c| *c == b'\n').unwrap_or(t.len());
                    if n > 0 && t[n - 1] == b'\r' {
                        n -= 1;
                    }
                } else {
                    let mut d = 0;
                    loop {
                        if t[n..].starts_with(b"/*") {
                            d += 1;
                            n += 2;
                        } else if t[n..].starts_with(b"*/") {
                            d -= 1;
                            n += 2;
                            if d == 0 {
                                break;
                            }
                        } else {
                            n += 1;
                        }
                        if n >= t.len() {
                            break;
                        }
                    }
                }
                if mark(t) {
                    let v = tok(k::STR, g.syms.intern(key_of(&g.src, s, n) | 1 << 63, s as u32));
                    l.push((q, self.pos - self.start));
                    for t in [k::HASH, tok(k::LB, 4), tok(k::IDENT, s::DOC), k::EQ, v, k::RB] {
                        self.push(t, Side::place(q));
                    }
                }
                s += n;
            }
            s = e + g.raw_len(q);
        }
        let at = self.done(1).0 - 2;
        l.iter().map(|x| (x.0, at + x.1)).collect()
    }
}
