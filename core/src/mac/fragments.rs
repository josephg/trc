//! The kinds of fragments, `$x:expr` and so on.
use super::*;

/// What a variable of a rule takes. In the order of their names among the symbols, from `s::FR_BLOCK` on. The `NTC`
/// behind a fragment that was matched has its kind as payload.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub enum Fragment {
    Block,
    Expr,
    /// `expr_2021`, or an `expr` in a macro of an edition before 2024: neither `_` nor `const {..}`.
    Expr2021,
    Ident,
    Item,
    Lifetime,
    Literal,
    Meta,
    Pat,
    /// `pat_param`, or a `pat` in a macro of an edition before 2021: no `|` outside of brackets.
    PatParam,
    Path,
    Stmt,
    Tt,
    Ty,
    Vis,
}

/// Can a matched fragment that is passed on be matched as another kind?
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Fits {
    Yes,
    No,
    /// It is tried, and that is an error: no other rule is looked at.
    Fails,
    /// That depends on what is in it.
    Depends,
}

impl Fragment {
    pub const ALL: [Fragment; 15] = [
        Fragment::Block,
        Fragment::Expr,
        Fragment::Expr2021,
        Fragment::Ident,
        Fragment::Item,
        Fragment::Lifetime,
        Fragment::Literal,
        Fragment::Meta,
        Fragment::Pat,
        Fragment::PatParam,
        Fragment::Path,
        Fragment::Stmt,
        Fragment::Tt,
        Fragment::Ty,
        Fragment::Vis,
    ];
    /// The kind that has the name `sym`.
    pub fn named(sym: u32) -> Option<Fragment> {
        Self::ALL.get(sym.checked_sub(s::FR_BLOCK)? as usize).copied()
    }
    /// The token behind a fragment of this kind.
    pub fn close(self) -> u32 {
        tok(k::NTC, self as u32)
    }
    /// The kind that `close` made this token of.
    pub fn of_close(token: u32) -> Fragment {
        debug_assert_eq!(token.kind(), k::NTC);
        Self::ALL[token.payload() as usize]
    }
    pub fn is_expr(self) -> bool {
        matches!(self, Fragment::Expr | Fragment::Expr2021)
    }
    pub fn is_pat(self) -> bool {
        matches!(self, Fragment::Pat | Fragment::PatParam)
    }
    /// `$x:tt`, `$x:ident` and `$x:lifetime` are the tokens themselves: no brackets are ever around them.
    pub(super) fn is_plain(self) -> bool {
        matches!(self, Fragment::Tt | Fragment::Ident | Fragment::Lifetime)
    }
    /// Whether one of this kind that is passed on can be matched as a `wanted`.
    pub(super) fn fits(self, wanted: Fragment) -> Fits {
        // This kind is the row, the other one the column: yes, no, `e` for an error, `?`. From rustc 1.100, by
        // experiment.
        const TABLE: [&[u8; 15]; 15] = [
            b"yyynennnnnnyynn",
            b"eyynen?eyyeyynn",
            b"eyynen?eyyeyynn",
            b"nnnnnnnnnnnnnnn",
            b"nnnnynnnnnnyynn",
            b"nnnnnnnnnnnnnnn",
            b"eyynenyeyyeyynn",
            b"nnnnennyeeeeynn",
            b"nnnnenneyyeeynn",
            b"nnnnenneyyeeynn",
            b"nyynenn?yyyyyyn",
            b"ennnennenneyynn",
            b"nnnnnnnnnnnnnnn",
            b"nnnnenn?ee?eyyn",
            b"nnnnynnnnnnyyny",
        ];
        match TABLE[self as usize][wanted as usize] {
            b'y' => Fits::Yes,
            b'n' => Fits::No,
            b'e' => Fits::Fails,
            _ => Fits::Depends,
        }
    }
}

impl G {
    /// The kind of the matched fragment whose `NTO` is at `q`.
    #[inline]
    pub fn fragment_at(&self, q: u32) -> Fragment {
        Fragment::of_close(self.tok(q + self.tok(q).payload()))
    }
    /// An `expr` of a program before 2024 is what `expr_2021` is later.
    pub fn frag_name(&self, kind: Fragment) -> &'static str {
        let is_old = || self.crates.last().is_some_and(|c| c.edition.as_str() < "2024");
        let shown = if kind == Fragment::Expr2021 && is_old() {
            Fragment::Expr
        } else {
            kind
        };
        PRE[(s::FR_BLOCK + shown as u32) as usize]
    }
}

#[test]
fn fragments_have_the_order_of_their_names() {
    for (i, kind) in Fragment::ALL.into_iter().enumerate() {
        assert_eq!(kind as usize, i);
        assert_eq!(Fragment::named(s::FR_BLOCK + i as u32), Some(kind));
        assert_eq!(Fragment::of_close(kind.close()), kind);
    }
    assert_eq!(Fragment::named(s::FR_BLOCK - 1), None);
    assert_eq!(Fragment::named(s::FR_BLOCK + 15), None);
}
