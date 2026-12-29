//! What is wrong where no expression, type, pattern or item begins: programs that are not Rust, or not stable Rust, get
//! here by a few known ways.
use super::*;

/// Is it no part of a path without arguments?
pub(super) fn not_path(t: u32) -> bool {
    t != k::PATH && !matches!(t.kind(), k::IDENT | k::KW)
}
impl Fx<'_> {
    /// `yes` if the program may use the feature, which we do not have, else that it is experimental.
    pub(super) fn gate(&self, feature: &str, what: &str) -> ! {
        if self.g.feature(feature) {
            self.err(format!("unsupported: the feature `{feature}`"))
        }
        self.err(what)
    }
    /// The path `a..b` as rustc says it, with the arguments that are written there.
    pub(super) fn path_text(&self, a: u32, b: u32) -> String {
        if (a..b).any(|q| not_path(self.g.tok(q))) {
            return crate::requires::as_written(self.g, a, b)
                .replace(" ::", "::")
                .replace("::<", "<");
        }
        (a..b)
            .map(|q| {
                if self.g.tok(q) == k::PATH {
                    "::"
                } else {
                    self.g.name(self.g.tok(q).payload())
                }
            })
            .collect()
    }
    /// No type begins at the cursor.
    #[cold]
    pub(super) fn no_type(&self) -> ! {
        let t = self.t().kind();
        if self.p > 0
            && self.g.tok(self.p - 1) == k::EQ
            && matches!(t, k::INT | k::INTBIG | k::CHAR | k::BYTE | k::STR | k::MINUS | k::LC)
        {
            fail(self.p.saturating_sub(2), "associated const equality is incomplete");
        }
        if t == k::HASH {
            self.gate("where_clause_attrs", "attributes in `where` clause are unstable");
        }
        if self.t() == k::DOT2 && self.peek(1) == half::DOT {
            self.err("C-variadic type `...` may not be nested inside another type");
        }
        self.err("expected type")
    }
    /// The type of an argument is wrong, at `q`. If the call has another number of arguments than the fn has
    /// parameters, that is told, as rustc does.
    #[cold]
    pub(super) fn miscounted(&mut self, q: u32) {
        let (g, (open, wanted)) = (self.g, self.counted);
        if g.tok(open).kind() != k::LP {
            return;
        }
        let end = open + g.tok(open).payload();
        if q <= open || q >= end {
            return;
        }
        let (mut p, mut n) = (open + 1, 0);
        while p < end {
            let t = g.tok(p);
            match t.kind() {
                // The error is within a block or another call, or commas may stand between angles or the bars of a
                // closure.
                k::LP | k::LB | k::LC | k::NTO => {
                    let close = p + t.payload();
                    if p < q && q < close {
                        return;
                    }
                    p = close;
                }
                k::OR | k::OROR | k::PATH if t != k::PATH || matches!(g.tok(p + 1), k::LT | k::SHL) => return,
                k::COMMA => n += 1,
                _ => {}
            }
            p += 1;
        }
        if end > open + 1 && g.tok(end - 1) != k::COMMA {
            n += 1;
        }
        if wanted >> 31 == 0 && n != wanted {
            self.miscalled(open, wanted);
        }
    }
    /// `&x as *const u8`, where `x` is an integer or a float of which no more is known, or an array of such: the cast
    /// does not tell what it is. When all else is known it must be right as it is.
    #[cold]
    pub(super) fn cast_later(&mut self, e: E, from: Ty, to: Ty) -> Option<E> {
        let ((kf, a), (kt, b)) = (self.der(from), self.der(to));
        if kf > MUTREF {
            return None;
        }
        let open = |x: &Self, t: Ty| {
            let t = x.sh(t);
            (mods(t) == 0 && t.is_local() && matches!(x.lk(t), Lt::IntVar | Lt::FloatVar)).then_some(t)
        };
        let known = |x: &Self, t: Ty| {
            let t = x.sh(t);
            (mods(t) == 0 && !t.is_local() && (is_int(t) || is_float(t))).then_some(t)
        };
        let list = if let Lt::Array(el, n) = self.lk_any(a) {
            Some((el, n))
        } else {
            None
        };
        let slice = if let Lt::Slice(el) = self.lk_any(b) {
            Some(el)
        } else {
            None
        };
        let (is, wants) = match (list, slice) {
            (Some((el, _)), Some(b)) => (open(self, el)?, known(self, b)?),
            (Some((el, _)), None) if kt >= CPTR => (open(self, el)?, known(self, b)?),
            (None, None) => (open(self, a)?, known(self, b)?),
            _ => return None,
        };
        self.room.ptr_casts.push((is, wants, from, to, self.room.p - 1));
        let (Some((_, n)), Some(_)) = (list, slice) else {
            return Some(e.typed(to));
        };
        let p = self.s(e);
        Some(E::new(to, F(p, self.len_val(n))))
    }
    /// All types are known: were those casts right?
    #[cold]
    pub(super) fn settle_casts(&mut self) {
        for (is, wants, from, to, tk) in std::mem::take(&mut self.ptr_casts) {
            if self.norm(is, true) == wants {
                continue;
            }
            self.wrong_cast(from, to, self.start_of_cast(tk));
        }
    }
    /// Where the variable that is at `q`, not a field or a path, is declared by a `let` or as the parameter of a
    /// closure.
    pub(super) fn declared(&self, q: u32) -> Option<u32> {
        let name = self.g.tok(q);
        if name.kind() != k::IDENT || matches!(self.g.tok(q - 1).kind(), k::DOT | k::PATH) {
            return None;
        }
        let first = if q >= crate::X0 {
            q - (q - crate::X0).min(4096)
        } else {
            self.g.fns[self.cur.unwrap()].body()
        };
        let binds = |p: &u32| {
            self.g.tok(*p) == name
                && matches!(self.g.tok(p - 1), t if t == kw(s::LET) || t == kw(s::MUT) || t == kw(s::REF) || t == k::OR)
        };
        (first..q).skip(1).rev().find(binds)
    }
    /// Where a move is told: at the end of what is moved, or if a pattern does it, at the value that the pattern takes
    /// apart.
    #[cold]
    pub(super) fn moves_at(&self) -> u32 {
        let end = self.p.saturating_sub(1);
        if self.d.binds {
            self.scrutinee().unwrap_or(end)
        } else {
            end
        }
    }
    /// The first token of what the `let` or `match` around the cursor, which is in a pattern of it, takes apart. It
    /// goes back out of each bracket.
    fn scrutinee(&self) -> Option<u32> {
        let g = self.g;
        // `inner`: how many brackets are to be skipped. `near`: has it met nothing yet that separates patterns, since
        // the last bracket that it left?
        let (mut inner, mut near, mut left) = (0u32, true, false);
        let mut q = self.p;
        loop {
            q = q.checked_sub(1)?;
            let t = g.tok(q);
            match t.kind() {
                63 | k::EOF => return None,
                k::RP | k::RB | k::RC | k::NTC => inner += 1,
                k::LP | k::LB | k::LC | k::NTO if inner != 0 => inner -= 1,
                k::LP | k::LB | k::LC | k::NTO => (near, left) = (true, true),
                _ if inner != 0 => {}
                k::COMMA | k::SEMI | k::FATARROW | k::EQ | k::OR => near = false,
                k::KW if near && t == kw(s::LET) => return g.skip_eq(q).map(|q| q + 1),
                k::KW if near && left && t == kw(s::MATCH) => return Some(q + 1),
                _ => {}
            }
        }
    }
    /// The token before the one at `q`, without the marks around what a macro was given.
    #[cold]
    pub(super) fn before(&self, q: u32) -> u32 {
        (1..q).rev().find(|q| self.g.tok(*q).kind() != k::NTC).unwrap_or(q)
    }
}

/// What to say of the token at `q`, with which nothing begins: `else_` unless a macro made it.
#[cold]
pub fn left_over(g: &G, q: u32, else_: &str) -> String {
    let t = g.tok(q);
    if q < crate::X0 || t == k::EOF {
        return else_.to_string();
    }
    let what = if t.kind() == k::NTO {
        format!("`{}` metavariable", g.frag_name(g.fragment_at(q)))
    } else {
        format!("`{}`", g.tok_text(t))
    };
    format!("macro expansion ignores {what} and any tokens following")
}
/// No item begins at `q`.
#[cold]
pub fn no_item(g: &G, q: u32) -> ! {
    let word = |q: u32, w: &str| matches!(g.tok(q).kind(), k::IDENT | k::KW) && g.name(g.tok(q).payload()) == w;
    let is_fn = |q: u32| g.tok(q) == kw(s::FN) || g.tok(q) == kw(s::UNSAFE);
    let gated = |feature: &str, what: &str| {
        if g.feature(feature) {
            format!("unsupported: {what}")
        } else {
            format!("{what} is experimental, see the feature `{feature}`")
        }
    };
    fail(
        q,
        match () {
            _ if word(q, "async") && (is_fn(q + 1) || word(q + 1, "gen")) && g.edition_of(q) == "2015" => {
                "`async fn` is not permitted in Rust 2015".to_string()
            }
            _ if word(q, "reuse") && matches!(g.tok(q + 1).kind(), k::IDENT | k::KW | k::PATH | k::LT) => {
                gated("fn_delegation", "`reuse`, the delegation to another fn,")
            }
            _ if (q..q + 3).all(|q| g.tok(q) == k::MINUS) => gated("frontmatter", "a frontmatter"),
            _ if g.tok(q).kind() == k::IDENT && g.tok(q + 1).kind() == k::EOF => {
                "expected one of `!` or `::`, found `<eof>`".to_string()
            }
            _ => left_over(g, q, "expected item"),
        },
    )
}
