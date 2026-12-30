//! What is wrong where no expression, type, pattern or item begins: programs that are not Rust, or not stable Rust, get
//! here by a few known ways.
use super::*;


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
