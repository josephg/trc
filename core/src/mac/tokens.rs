//! What macros and grammar ask of a single token.
use super::*;

/// Where the path that ends with the name at `q` starts.
pub fn call_start(g: &G, mut q: u32) -> u32 {
    while g.tok(q - 1) == k::PATH {
        q -= 1;
        let before = g.tok(q - 1);
        // `match ::std::vec![1]`: that word is none of the path.
        let is_word = [s::MATCH, s::RETURN, s::IN, s::IF, s::WHILE, s::BREAK, s::ELSE, s::MOVE, s::MUT]
            .iter()
            .any(|word| before == kw(*word));
        let is_part = matches!(before.kind(), k::IDENT | k::KW) && !is_word;
        if !is_part {
            break;
        }
        q -= 1;
    }
    q
}

/// Is one a keyword and the other a name with the same letters? It is a keyword of a later edition than that of the
/// crate one is from.
#[inline]
pub(super) fn same_word(x: u32, t: u32) -> bool {
    x ^ t == k::IDENT ^ k::KW && (x.kind() == k::KW || t.kind() == k::KW)
}

impl G {
    /// What the token `t` at `q` is for a macro, and how many tokens that is: `<-` and `...` are one, and two in our
    /// text.
    #[inline]
    pub fn glued(&self, q: u32, t: u32) -> Sign {
        match (t, self.tok(q + 1)) {
            (k::LT, half::MINUS) => Sign { is: odd::LEFT_ARROW, tokens: 2 },
            (k::DOT2, half::DOT) => Sign { is: odd::DOT3, tokens: 2 },
            _ => Sign { is: t, tokens: 1 },
        }
    }
}

/// What a macro takes as one token: which, and how many of ours that is.
pub struct Sign {
    pub is: u32,
    pub tokens: u32,
}

/// What the lexer reports as an identifier before a `!` is one.
#[inline]
pub fn norm(t: u32) -> u32 {
    if t.kind() == k::MACID {
        t - k::MACID + k::IDENT
    } else {
        t
    }
}

#[inline]
pub fn opens(t: u32) -> bool {
    matches!(t.kind(), k::LP | k::LB | k::LC | k::NTO)
}

#[inline]
pub fn closes(t: u32) -> bool {
    matches!(t.kind(), k::RP | k::RB | k::RC | k::NTC)
}

/// Also `$crate`, which has a symbol of its own per crate.
pub fn dollar(t: u32) -> bool {
    t.kind() == k::KW && t.payload() >= s::NPRE
}

pub(super) fn path_kw(t: u32) -> bool {
    t.kind() == k::KW && (matches!(t.payload(), s::SELF | s::SELFTY | s::SUPER | s::CRATE) || t.payload() >= s::NPRE)
}

pub fn literal(t: u32) -> bool {
    matches!(t.kind(), k::INT..=k::BSTR) || t == kw(s::TRUE) || t == kw(s::FALSE)
}

pub(super) fn begins_expr(t: u32) -> bool {
    match t.kind() {
        k::IDENT
        | k::MACID
        | k::INT..=k::LIFE
        | k::LP
        | k::LB
        | k::LC
        | k::NTO
        | k::BANG
        | k::MINUS
        | k::STAR
        | k::OR
        | k::OROR
        | k::AND
        | k::ANDAND
        | k::DOT2
        | k::DOT2EQ
        | k::LT
        | k::SHL
        | k::PATH
        | k::HASH => true,
        k::KW => {
            path_kw(t)
                || matches!(
                    t.payload(),
                    s::ASYNC
                        | s::DO
                        | s::BOX
                        | s::BREAK
                        | s::CONST
                        | s::CONTINUE
                        | s::FALSE
                        | s::FOR
                        | s::IF
                        | s::LET
                        | s::LOOP
                        | s::MATCH
                        | s::MOVE
                        | s::RETURN
                        | s::TRUE
                        | s::TRY
                        | s::UNSAFE
                        | s::WHILE
                        | s::YIELD
                        | s::STATIC
                )
        }
        _ => false,
    }
}

pub(super) fn begins_type(t: u32) -> bool {
    match t.kind() {
        k::IDENT
        | k::MACID
        | k::LP
        | k::LB
        | k::BANG
        | k::STAR
        | k::AND
        | k::ANDAND
        | k::LIFE
        | k::LT
        | k::SHL
        | k::PATH => true,
        k::ODD => t == odd::QUEST,
        k::KW => {
            path_kw(t)
                || matches!(
                    t.payload(),
                    s::UNDERSCORE | s::FOR | s::IMPL | s::FN | s::UNSAFE | s::EXTERN | s::TYPEOF | s::DYN
                )
        }
        _ => false,
    }
}

/// Does an expression that starts like this end with its block, where a statement may start?
pub(super) fn blocklike(t: u32) -> bool {
    matches!(t.kind(), k::LC | k::LIFE)
        || t.kind() == k::KW
            && matches!(t.payload(), s::UNSAFE | s::IF | s::MATCH | s::LOOP | s::WHILE | s::FOR | s::TRY)
}

impl G {
    /// The next token, or the one behind the brackets that open at `q`.
    pub fn behind_tree(&self, q: u32) -> u32 {
        q + if opens(self.tok(q)) { self.tok(q).payload() } else { 0 } + 1
    }
    /// The next `=` behind `q` that is not in brackets.
    #[cold]
    pub fn skip_eq(&self, mut q: u32) -> Option<u32> {
        loop {
            match self.tok(q).kind() {
                k::EQ => return Some(q),
                k::SEMI | k::EOF | k::RP | k::RB | k::RC => return None,
                _ => {}
            }
            q += if opens(self.tok(q)) { self.tok(q).payload() } else { 0 } + 1;
        }
    }
}

/// Is there a macro at `p`, or a path to one?
#[cold]
#[inline(never)]
pub fn at_mac(g: &G, p: u32) -> bool {
    let mut q = p;
    if g.tok(q).kind() == k::MACID {
        return true;
    }
    if g.tok(q) == k::PATH {
        q += 1;
    }
    while matches!(g.tok(q).kind(), k::IDENT | k::KW) && g.tok(q + 1) == k::PATH {
        q += 2;
    }
    q != p && g.tok(q).kind() == k::MACID
}
