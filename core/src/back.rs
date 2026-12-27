//! Looking back from a place among the tokens, for messages, lints and attributes: what an item, an attribute or an
//! operand begins with.
//!
//! In front of the first token of a file or an expansion there are other things, which are no tokens or belong to
//! something else. Whoever counts down by hand has to think of that each time; `Back` ends there.
use crate::{glob::*, lex::*, mac};

/// A place between two tokens. It moves only towards the beginning.
#[derive(Clone, Copy)]
pub struct Back<'g> {
    g: &'g G,
    /// Of the token behind it.
    at: u32,
}
impl G {
    /// In front of the token at `q`.
    #[inline]
    pub fn back(&self, q: u32) -> Back<'_> {
        Back { g: self, at: q }
    }
}
impl Back<'_> {
    /// The token behind it: the last that was gone over, or the one it was made with.
    #[inline]
    pub fn at(&self) -> u32 {
        self.at
    }
    /// That token.
    #[inline]
    fn token(&self) -> u32 {
        self.g.tok(self.at)
    }
    /// The token in front of it, or `None` at the beginning.
    #[inline]
    pub fn peek(&self) -> Option<u32> {
        let t = self.g.tok(self.at.checked_sub(1)?);
        (!matches!(t.kind(), k::EOF | CONTEXT)).then_some(t)
    }
    /// Goes over that token.
    #[inline]
    pub fn step(&mut self) -> Option<u32> {
        let t = self.peek()?;
        self.at -= 1;
        Some(t)
    }
    /// The same if it is such a token.
    #[inline]
    pub fn step_if(&mut self, is: impl FnOnce(u32) -> bool) -> bool {
        let goes = self.peek().is_some_and(is);
        self.at -= goes as u32;
        goes
    }
    /// Goes over all that is in brackets if there are some in front of it: where they open and close.
    pub fn group(&mut self) -> Option<(u32, u32)> {
        self.peek().filter(|t| mac::closes(*t))?;
        // Attributes are long, as documentation is one, and each item is asked for its own: one test for a token that
        // is none of these.
        const CLOSE: u64 = 1 << k::RP | 1 << k::RB | 1 << k::RC | 1 << k::NTC;
        const OPEN: u64 = 1 << k::LP | 1 << k::LB | 1 << k::LC | 1 << k::NTO;
        const STOP: u64 = CLOSE | OPEN | 1 << k::EOF | 1 << CONTEXT;
        let (mut q, mut depth) = (self.at, 0);
        while q != 0 {
            q -= 1;
            let kind = 1 << self.g.tok(q).kind();
            if kind & STOP == 0 {
                continue;
            }
            if kind & CLOSE != 0 {
                depth += 1;
            } else if kind & OPEN != 0 {
                depth -= 1;
                if depth == 0 {
                    let close = self.at - 1;
                    self.at = q;
                    return Some((q, close));
                }
            } else {
                break;
            }
        }
        None
    }
    /// Goes over `<..>`: where the first `<` and the last `>` or `>>` are. `None` if that is an operator: then
    /// something is in front of it that is in no list of arguments.
    pub fn angles(&mut self) -> Option<(u32, u32)> {
        self.peek().filter(|t| matches!(*t, k::GT | k::SHR))?;
        let (mut to, mut depth) = (*self, 0);
        loop {
            if to.group().is_some() {
                continue;
            }
            match to.step()?.kind() {
                k::GT => depth += 1,
                k::SHR => depth += 2,
                k::LT => depth -= 1,
                k::SHL => depth -= 2,
                k::SEMI | k::ANDAND | k::OROR => return None,
                _ if mac::opens(to.token()) => return None,
                _ => {}
            }
            if depth <= 0 {
                let close = self.at - 1;
                *self = to;
                return Some((to.at, close));
            }
        }
    }
    /// Goes over `#[..]`: where the brackets open and close.
    pub fn attribute(&mut self) -> Option<(u32, u32)> {
        let mut to = *self;
        let brackets = to.group().filter(|(open, _)| self.g.tok(*open).kind() == k::LB)?;
        to.step_if(|t| t == k::HASH).then(|| {
            *self = to;
            brackets
        })
    }
    /// Goes over `pub(crate)` and the like.
    pub fn restricted_pub(&mut self) -> bool {
        let mut to = *self;
        let is =
            to.group().is_some_and(|(open, _)| self.g.tok(open).kind() == k::LP) && to.step_if(|t| t == kw(s::PUB));
        if is {
            *self = to;
        }
        is
    }
}
