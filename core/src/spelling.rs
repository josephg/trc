//! Lints of words.rs about how something is written that has a clearer form, or that is easy to misread.
use crate::lex::Token;
use crate::{
    lex::{k, kw, s},
    lint::{close, l, regions_kept},
    words::Reader,
};

/// Does an operand end with `t`, so that a `-` behind it has two?
fn ends_operand(t: u32) -> bool {
    matches!(
        t.kind(),
        k::IDENT | k::INT | k::INTBIG | k::FLOAT | k::CHAR | k::BYTE | k::STR | k::RP | k::RB | k::RC | k::ODD
    ) || t == kw(s::SELF)
}

impl Reader<'_> {
    /// Token `q` of a file; the innermost brackets around it end at `around`.
    pub fn spell(&mut self, q: u32, around: Option<u32>) {
        let t = self.g.tok(q);
        match t.kind() {
            k::IDENT | k::MACID | k::LIFE => {
                self.letters(q);
                if t.kind() == k::IDENT && self.g.name(t.payload()) == "Drop" {
                    self.drop_trait(q, around);
                }
            }
            k::KW => match t.payload() {
                s::USE if self.g.item_at(q) => self.braces(q),
                s::FN | s::STRUCT | s::ENUM | s::TRAIT | s::IMPL | s::TYPE if q >= self.head => self.head_of(q),
                _ => {}
            },
            _ if t == k::MINUS => self.minus(q),
            _ => {}
        }
    }
    fn letters(&mut self, q: u32) {
        let n = self.g.tok(q).payload();
        if !self.g.name(n).is_ascii() && self.told.insert(n) {
            self.say(q, l::non_ascii_idents, "identifier contains non-ASCII characters".into());
        }
    }
    /// The item whose keyword is at `q` begins: notes where its body does.
    fn head_of(&mut self, q: u32) {
        let g = self.g;
        if g.tok(q) == kw(s::TRAIT) && g.name(g.tok(q + 1).payload()) == "Drop" && g.tok(q + 1).kind() == k::IDENT {
            self.own_drop = true;
        }
        // `fn(..)` and `impl Trait` are types.
        if g.tok(q) == kw(s::FN) && g.tok(q + 1).kind() != k::IDENT || g.tok(q) == kw(s::IMPL) && !g.item_at(q) {
            return;
        }
        let mut e = q + 1;
        while !matches!(g.tok(e).kind(), k::LC | k::SEMI | k::RC | k::EOF) {
            e = if matches!(g.tok(e).kind(), k::LP | k::LB) {
                close(g, e)
            } else {
                e
            } + 1;
        }
        self.head = e;
    }
    /// The name `Drop` at `q`: is it a bound, or behind `dyn`?
    fn drop_trait(&mut self, q: u32, around: Option<u32>) {
        let g = self.g;
        if matches!(g.tok(q + 1), k::PATH | k::EQ) {
            return;
        }
        let mut before = q - 1;
        while g.tok(before) == k::PATH {
            before -= if g.tok(before - 1).kind() == k::IDENT { 2 } else { 1 };
        }
        let t = g.tok(before);
        // In a result `impl Drop` says what the caller gets, so only those within the parentheses count.
        let in_head = q < self.head && around.is_none_or(|e| e >= self.head);
        if t == kw(s::DYN) {
            self.say(
                q,
                l::dyn_drop,
                "types that do not implement `Drop` can still have drop glue, consider instead \
                using `std::mem::needs_drop` to detect whether a type is trivially dropped"
                    .into(),
            );
        } else if t == kw(s::IMPL) && around.is_some_and(|e| e < self.head)
            || matches!(t, k::COLON | k::PLUS) && in_head
        {
            self.say(
                q,
                l::drop_bounds,
                "bounds on `Drop` are most likely incorrect, consider instead using \
                `std::mem::needs_drop` to detect whether a type can be trivially dropped"
                    .into(),
            );
        }
    }
    /// `use a::{b};`
    fn braces(&mut self, item: u32) {
        let g = self.g;
        let mut q = item + 1;
        while !matches!(g.tok(q).kind(), k::SEMI | k::EOF) {
            if g.tok(q).kind() == k::LC {
                let e = close(g, q);
                let last = if g.tok(e - 1) == k::COMMA { e - 1 } else { e };
                let single = last > q + 1 && (q + 1..last).all(|p| !matches!(g.tok(p).kind(), k::COMMA | k::LC));
                let renamed = (q + 1..last).find(|p| g.tok(*p) == kw(s::AS)).unwrap_or(last);
                if single && g.tok(renamed - 1) != kw(s::SELF) {
                    let name = if g.tok(last - 1) == k::STAR {
                        "*"
                    } else {
                        g.name(g.tok(last - 1).payload())
                    };
                    self.say(item, l::unused_import_braces, format!("braces around {name} is unnecessary"));
                }
            }
            q += 1;
        }
    }
    /// `-1.abs()` is `-(1.abs())`.
    fn minus(&mut self, q: u32) {
        let g = self.g;
        let called = matches!(g.tok(q + 1).kind(), k::INT | k::INTBIG | k::FLOAT)
            && g.tok(q + 2) == k::DOT
            && g.tok(q + 3).kind() == k::IDENT
            && (g.tok(q + 4).kind() == k::LP || g.tok(q + 4) == k::PATH);
        if called && !ends_operand(g.tok(q - 1)) {
            self.say(
                q,
                l::ambiguous_negative_literals,
                "`-` has lower precedence than method calls, which might be unexpected".into(),
            );
        }
    }
    /// `break 'a loop {}`, `break 'a {}`: also in what macros have made.
    pub fn breaks(&mut self) {
        let g = self.g;
        for (a, b) in regions_kept(g) {
            for q in a..b {
                if g.tok(q) != kw(s::BREAK) || g.tok(q + 1).kind() != k::LIFE || g.tok(q + 2) == k::COLON {
                    continue;
                }
                let mut p = q + 2;
                if g.tok(p).kind() == k::NTO {
                    p += 1;
                }
                let first = g.tok(p);
                if first.kind() != k::LC && first != kw(s::LOOP) && first != kw(s::WHILE) && first != kw(s::FOR) {
                    continue;
                }
                while g.tok(p).kind() != k::LC {
                    if matches!(g.tok(p).kind(), k::SEMI | k::EOF) {
                        break;
                    }
                    p = if matches!(g.tok(p).kind(), k::LP | k::LB) {
                        close(g, p)
                    } else {
                        p
                    } + 1;
                }
                if g.tok(p).kind() != k::LC {
                    continue;
                }
                p = close(g, p) + 1;
                if g.tok(p).kind() == k::NTC {
                    p += 1;
                }
                // More of an expression may follow.
                if !matches!(g.tok(p).kind(), k::SEMI | k::RC | k::RP | k::COMMA) {
                    continue;
                }
                self.say(
                    q,
                    l::break_with_label_and_loop,
                    "this labeled break expression is easy to confuse with an \
                    unlabeled break with a labeled value expression"
                        .into(),
                );
            }
        }
    }

    /// `#[doc(..)]`: `at` is behind the name, `crate_level` for one of the whole crate.
    pub fn doc_attribute(&mut self, at: u32, crate_level: bool) {
        let g = self.g;
        let empty = g.tok(at).kind() == k::RB || g.tok(at).kind() == k::LP && g.tok(at + 1).kind() == k::RP;
        if empty {
            return self.say(
                at - 1,
                l::invalid_doc_attributes,
                "valid forms for the attribute are `#[doc(alias)]`, `#[doc(hidden)]` and others".into(),
            );
        }
        if g.tok(at).kind() != k::LP {
            return;
        }
        let end = close(g, at);
        let mut q = at + 1;
        while q < end {
            let next = g.skip_field(q, end);
            if g.tok(q).kind() == k::IDENT || g.tok(q).kind() == k::KW {
                self.doc_word(q, next, crate_level);
            }
            q = next;
        }
    }
    /// One of the words in it, up to `end`.
    fn doc_word(&mut self, q: u32, end: u32, crate_level: bool) {
        let g = self.g;
        let mut e = q + 1;
        while g.tok(e) == k::PATH {
            e += 2;
        }
        let name: Vec<&str> = (q..e).step_by(2).map(|q| g.name(g.tok(q).payload())).collect();
        let name = name.join("::");
        match name.as_str() {
            "html_favicon_url"
            | "html_logo_url"
            | "html_no_source"
            | "html_playground_url"
            | "html_root_url"
            | "issue_tracker_base_url" => {
                if !crate_level {
                    self.say(
                        q,
                        l::invalid_doc_attributes,
                        "this attribute can only be applied at the crate level".into(),
                    );
                }
            }
            "alias" | "hidden" | "inline" | "no_inline" | "masked" | "cfg" | "notable_trait" | "keyword"
            | "attribute" | "fake_variadic" | "search_unbox" | "rust_logo" | "auto_cfg" => {}
            "test" if g.tok(e).kind() != k::LP => {
                self.say(q, l::invalid_doc_attributes, "`#[doc(test(...)]` takes a list of attributes".into())
            }
            "test" => {
                let list_end = close(g, e);
                let mut p = e + 1;
                while p < list_end {
                    let word = if g.tok(p).kind() == k::IDENT {
                        g.name(g.tok(p).payload())
                    } else {
                        ""
                    };
                    match word {
                        "attr" | "no_crate_inject" => {}
                        "" => {
                            self.say(p, l::invalid_doc_attributes, "`#![doc(test(...)]` does not take a literal".into())
                        }
                        _ => self.say(p, l::invalid_doc_attributes, format!("unknown `doc(test)` attribute `{word}`")),
                    }
                    p = g.skip_field(p, list_end);
                }
            }
            _ if e <= end => self.say(q, l::invalid_doc_attributes, format!("unknown `doc` attribute `{name}`")),
            _ => {}
        }
    }
}
