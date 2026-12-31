//! Lexer. What a token is says the crate `derust-tokens`. No positions are stored: diagnostics re-lex.
mod blocks;
mod docs;
mod literals;
mod names;
mod scan;
mod table;

pub use derust_tokens::*;

pub use blocks::{ends, line_at, newlines, word};
pub use literals::{float_lit, int_lit, is_cstr, lit_end, lit_text, num_end, str_bytes};
pub use table::{key_of, raw_bit, Syms};

use scan::scan;
use std::sync::atomic::{AtomicU32, Ordering::*};

/// Largest token position + 1, source and expansions together: `Def` has 28 bits for one. So far behind each token is
/// its `side` word, see side.rs.
pub const XMAX: usize = 1 << 30;
/// What is wrong in the text, and where.
pub struct LexErr(pub usize, pub Fault);
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fault {
    /// Nothing in this chunk opens it.
    Unmatched,
    /// Nothing in the file opens it.
    Unexpected,
    /// `(}`
    Mismatched,
    /// `(` up to the end.
    Unclosed,
    /// `\r` without `\n` where there may be none.
    BareCr(&'static str),
    /// Right, but more than derust can count.
    TooManyDocs,
    /// Here stands what can't go on with the text before it, as this says.
    Syntax(&'static str),
    Else(&'static str),
}
impl Fault {
    pub fn text(self) -> &'static str {
        match self {
            Fault::Unmatched => "unmatched closing bracket",
            Fault::Unexpected => "unexpected closing delimiter",
            Fault::Mismatched => "mismatched closing bracket",
            Fault::Unclosed => "unclosed bracket",
            Fault::TooManyDocs => "unsupported: this many documentation comments without text",
            Fault::Syntax(text) | Fault::BareCr(text) | Fault::Else(text) => text,
        }
    }
}

/// `}` and `{` tokens (local indices) whose partner is in another chunk.
#[derive(Default)]
pub struct Loose {
    /// Every doc comment is an attribute, whatever follows: the text that a proc macro parses.
    pub docs: bool,
    pub close: Vec<u32>,
    pub open: Vec<u32>,
    /// `Syms::strict`, if the text is of another crate.
    pub strict: Option<bool>,
}

/// Room for so many tokens that are not to stay.
pub fn buffer(tokens: usize) -> Vec<AtomicU32> {
    (0..tokens).map(|_| AtomicU32::new(0)).collect()
}
/// Lexes `src[p..end]`; `src` must be followed by at least 128 NUL bytes. Tokens go to `out`.
/// `pos` optionally receives byte offsets (diagnostics only). Returns the token count (without EOF).
///
/// Works on bitmaps: one bit per token start (identifier runs, and every punctuation byte), so
/// whitespace costs nothing and identifier lengths come from a count-trailing-zeros.
pub fn lex(
    src: &[u8],
    begin: usize,
    end: usize,
    out: &[AtomicU32],
    syms: &Syms,
    pos: Option<&mut Vec<u32>>,
    loose: Option<&mut Loose>,
) -> Result<usize, LexErr> {
    let nth = (out.as_ptr() as usize).wrapping_sub(syms.places.0) / 4;
    let r = if pos.is_some() {
        scan::<true, false>(src, (begin, end), out, syms, pos, &[], loose)
    } else if nth < syms.places.1.len() {
        scan::<false, true>(src, (begin, end), out, syms, None, &syms.places.1[nth..], loose)
    } else {
        scan::<false, false>(src, (begin, end), out, syms, None, &[], loose)
    };
    if syms.e15 {
        if let Ok(n) = r {
            unkey(&out[..n], syms);
        }
    }
    r
}
/// See `Syms::e15`.
fn unkey(l: &[AtomicU32], syms: &Syms) {
    let get = |i: usize| l[i].load(Relaxed);
    for i in 0..l.len() {
        let t = get(i);
        if t.kind() != k::KW || !matches!(t.payload(), s::ASYNC | s::AWAIT | s::TRY | s::DYN) {
            continue;
        }
        // `dyn` is one only before a bound.
        if t == kw(s::DYN) {
            if let Some(n) = l.get(i + 1).map(|n| n.load(Relaxed)) {
                if matches!(n.kind(), k::IDENT | k::LIFE)
                    || n == odd::DOLLAR
                    || n == odd::QUEST
                    || matches!(n, x if x == kw(s::FOR) || x == kw(s::CRATE) || x == kw(s::SELF) || x == kw(s::SUPER)
                        || x == kw(s::CONST))
                    || n.kind() == k::LP
                        && i > 0
                        && (matches!(get(i - 1).kind(), k::AND | k::LT | k::LIFE | k::ARROW)
                            || get(i - 1) == kw(s::MUT)
                            || get(i - 1) == kw(s::FOR))
                {
                    continue;
                }
            }
        }
        let mac = l.get(i + 1).is_some_and(|n| n.load(Relaxed) == k::BANG);
        if mac {
            syms.macs.store(true, Relaxed);
        }
        l[i].store(tok(if mac { k::MACID } else { k::IDENT }, t.payload()), Relaxed);
    }
}

const PREFIX: &str = "unknown literal prefix";
pub const SUFFIX: &str = "suffixes on string, byte and char literals are invalid";
