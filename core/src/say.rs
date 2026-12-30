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
