//! Where an error is told: its token may be in an expansion, but a message names places in the source.
use crate::{glob::*, lex::*, load::X0};

/// What an item says that has no `;` behind the token that it tells, see `G::no_semi`.
pub const NO_SEMI: &str = "no `;`";

impl G {
    /// Texts have numbers for the parameters of types: gives them their names.
    #[cold]
    fn name_params(&self, e: &mut CompileError) {
        let at = e.tok;
        let named = |text: &mut String| *text = crate::wording::with_names(self, text, at);
        named(&mut e.msg);
        if let Some(more) = &mut e.more {
            named(&mut more.label);
            more.wanted.iter_mut().for_each(named);
            more.beside.iter_mut().for_each(|place| named(&mut place.label));
            for remark in &mut more.remarks {
                named(&mut remark.text);
                remark.places.iter_mut().for_each(|place| named(&mut place.label));
            }
        }
    }
    /// There is no `;` behind `q`: that is missed at the end of the first line behind which an item or nothing more
    /// comes.
    #[cold]
    fn no_semi(&self, mut q: u32) -> u32 {
        let ends = |q: u32| {
            let t = self.tok(q);
            matches!(t.kind(), k::EOF | k::RC | k::HASH)
                || t.kind() == k::KW
                    && matches!(
                        t.payload(),
                        s::CONST
                            | s::FN
                            | s::LET
                            | s::STATIC
                            | s::STRUCT
                            | s::ENUM
                            | s::TYPE
                            | s::TRAIT
                            | s::IMPL
                            | s::USE
                            | s::MOD
                            | s::PUB
                            | s::EXTERN
                    )
        };
        let line = |q: u32| self.place(self.srcpos(q)).0;
        while !(ends(q) && (self.tok(q) == k::EOF || line(q) != line(q - 1))) {
            q = self.behind_tree(q);
        }
        q
    }
    /// Moves the error to the source: `tok` to the outermost call, `at` to where a macro of this crate has the token,
    /// if one does.
    #[cold]
    pub fn blame(&self, e: &mut CompileError) {
        if std::mem::replace(&mut e.placed, true) {
            return;
        }
        // At once, too: what macros wrote is there only until the next body is read.
        for next in e.more.iter_mut().flat_map(|more| &mut more.next) {
            self.blame(next)
        }
        self.name_params(e);
        self.move_to_beginning(e);
        let mut q = e.tok;
        e.tok = self.srcpos(q);
        if e.at.is_some() || q == NONE {
            return;
        }
        // The text is wrong: who reads on in it to guess what was meant may run into an error of its own.
        let known = guard(|| crate::mistakes::known_mistake(self, &e.msg, q)).unwrap_or(None);
        if let Some(known) = &known {
            q = known.at;
            e.tok = self.srcpos(q);
            if known.is_known && e.why.is_of_syntax() {
                e.why = Why::Ordinary;
            }
        }
        e.spot = e.tok;
        if known.is_some() {
            crate::mistakes::mark_parentheses(self, e, q);
        }
        // An error that says all itself has no more words for the place either.
        let is_said = e.more.as_ref().is_some_and(|more| more.is_unlabelled);
        let found = match known {
            Some(known) => known.text,
            None if is_said => e.msg.clone(),
            None => crate::wording::with_found(self, &e.msg, q),
        };
        let written = std::mem::replace(&mut e.msg, found);
        if q >= X0 {
            self.blame_macro(e, q);
        } else if !is_said && self.is_missed_before(&written, q) {
            e.tok = q - 1;
            e.spot = q - 1;
            e.at = self.cut(q - 1).map(|c| (c.file, self.offset(q - 1)));
        }
    }
    /// What finds an error knows a token of what is wrong, but it is told where that begins.
    fn move_to_beginning(&self, e: &mut CompileError) {
        if e.msg == NO_SEMI {
            *e = CompileError::new(self.no_semi(e.tok), "expected `;`").because(Why::Syntax);
        }
        if e.at.is_none() && e.tok < X0 && e.more.as_ref().is_some_and(|more| more.malformed.is_some()) {
            let name = e.tok;
            *e = guard(|| crate::malformed::explained(self, e.clone(), name)).unwrap_or_else(|_| e.clone());
        }
        if e.at.is_none() && e.tok != NONE {
            let begins = e.more.as_ref().and_then(|more| more.begins);
            e.tok = begins.unwrap_or_else(|| crate::spans::begin(self, &e.msg, e.tok));
        }
    }
    /// Does the error `msg` at `q` belong to the token before? What is missing at the end of a line, or of the file, is
    /// behind what is there.
    fn is_missed_before(&self, msg: &str, q: u32) -> bool {
        if q <= 1 || q < self.base.tok + 2 || !self.mine(q - 2) {
            return false;
        }
        match self.tok(q).kind() {
            k::EOF => true,
            k::COMMA | k::COLON | k::EQ | k::FATARROW | k::DOT | k::RP | k::RB => false,
            _ => {
                (msg == "expected `;`" || msg == "expected `,`" || msg.starts_with("expected `;` or"))
                    && self.place(q - 1).0 != self.place(q).0
            }
        }
    }
    /// The error is at `q` in an expansion: finds where a macro of this crate has that.
    fn blame_macro(&self, e: &mut CompileError, q: u32) {
        if self.tok(q).kind() == k::IDENT && self.tok(e.tok).kind() == k::STR {
            // `x` of `{x}` in a text.
            let name = self.name(self.tok(q).payload());
            if let Some(place) = crate::placeholders::name_in_text(self, e.tok, name) {
                e.at = self.cut(e.tok).map(|c| (c.file, place.start));
                e.spot = 0;
                e.more.get_or_insert_default().in_text.push(place);
                return;
            }
        }
        let q = self.of_macro(q, &e.msg);
        if let Some(p) = guard(|| self.text_of(q)).ok().filter(|p| *p != e.tok) {
            e.spot = p;
            e.at = self.cut(p).map(|c| (c.file, self.offset(p)));
        }
    }
    /// The token to blame instead of the one at `q` in an expansion, where a macro and its arguments wrote what is
    /// wrong together: one of the macro.
    #[cold]
    fn of_macro(&self, q: u32, msg: &str) -> u32 {
        let given = |q: u32| self.ctx(q).is_none();
        if msg.starts_with("unexpected end of an item") {
            let mut p = q - 1;
            while p > X0 && q - p < 32 && (given(p) || matches!(self.tok(p).kind(), k::NTO | k::NTC)) {
                p -= 1;
            }
            return if given(p) { q } else { p };
        }
        // `mod $i;` and `struct $i;` as a whole.
        if (msg.starts_with("cannot declare a file module") || msg.ends_with("is defined multiple times"))
            && given(q)
            && self.tok(q - 1).kind() == k::KW
            && !given(q - 1)
        {
            return q - 1;
        }
        // `$e` as a whole.
        if self.tok(q).kind() == k::NTO && msg.starts_with("non-exhaustive patterns") {
            return q + 1;
        }
        // `$s::V`, a value.
        if msg.starts_with("mismatched types") && given(q) && self.tok(q + 1) == k::PATH && !given(q + 1) {
            return q + 1;
        }
        q
    }
}
