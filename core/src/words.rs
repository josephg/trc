//! Lints that are read from the tokens alone, as they stand in the files: only if something asks for one, see lint.rs.
use crate::lex::Token;
use crate::{
    collect,
    glob::*,
    lex::{k, kw, odd, s},
    lint::{angles, close, cut_out, extent, hollow, l, open, regions},
};
use std::collections::{HashMap, HashSet};

/// Attributes that count once.
const ONCE: &[&str] = &[
    "inline",
    "must_use",
    "cold",
    "used",
    "no_mangle",
    "export_name",
    "link_section",
    "link_name",
    "track_caller",
    "non_exhaustive",
    "automatically_derived",
    "macro_use",
    "macro_export",
    "no_link",
    "path",
    "crate_name",
    "recursion_limit",
    "type_length_limit",
    "no_std",
    "no_implicit_prelude",
    "windows_subsystem",
    "no_builtins",
];
/// Attributes that are only for a whole crate.
const CRATE_ONLY: &[&str] = &[
    "crate_name",
    "crate_type",
    "recursion_limit",
    "type_length_limit",
    "no_std",
    "no_core",
    "no_main",
    "feature",
    "reexport_test_harness_main",
    "windows_subsystem",
];

pub(crate) struct Reader<'a> {
    pub(crate) g: &'a G,
    found: Vec<(u32, u8, String)>,
    /// Where the names of macros are defined that are not cut out.
    defined: Vec<u32>,
    /// What `extern crate` names, and those that are always there.
    crates: HashSet<u32>,

    /// See spelling.rs: names with other letters that were told, where the head of the last item ends, and whether the
    /// program has a trait `Drop` of its own.
    pub(crate) told: HashSet<u32>,
    pub(crate) head: u32,
    pub(crate) own_drop: bool,
    /// The symbol `c_void`, if that lint is on.
    void: Option<u32>,
}

pub fn read(g: &G) -> Vec<(u32, u8, String)> {
    let mut r = Reader {
        g,
        found: vec![],
        defined: vec![],
        crates: HashSet::new(),
        told: HashSet::new(),
        head: 0,
        own_drop: false,
        void: if g.lint.wants(l::c_void_returns) {
            g.syms.find("c_void")
        } else {
            None
        },
    };
    let files = regions(g, false);
    if g.lint.wants(l::absolute_paths_not_starting_with_crate) {
        r.crates = crates(g, &files);
    }
    for &(a, b) in &files {
        r.file(a, b);
        if g.lint.wants(l::varargs_without_pattern) {
            r.unnamed_dots(a, b);
        }
    }
    if g.lint.wants(l::unused_macro_rules) {
        r.found.extend(
            crate::mac::rules::unused(g, &r.defined)
                .into_iter()
                .map(|(q, m)| (q, l::unused_macro_rules, m)),
        );
    }
    if g.lint.wants(l::unused_macros) {
        r.macros();
    }
    if g.lint.wants(l::meta_variable_misuse) {
        r.found.extend(
            crate::metavars::read(g)
                .into_iter()
                .map(|(q, m)| (q, l::meta_variable_misuse, m)),
        );
    }
    if g.lint.wants(l::break_with_label_and_loop) {
        r.breaks();
    }
    if r.own_drop {
        r.found.retain(|x| x.1 != l::drop_bounds && x.1 != l::dyn_drop);
    }
    r.found
}
fn crates(g: &G, files: &[(u32, u32)]) -> HashSet<u32> {
    let mut l: HashSet<u32> = ["std", "core", "alloc"].iter().filter_map(|n| g.syms.find(n)).collect();
    // Only what the root names, and by its own name.
    let Some(&(a, b)) = files.first() else { return l };
    let mut q = a;
    while q < b {
        let t = g.tok(q);
        if t == kw(s::EXTERN) && g.tok(q + 1) == kw(s::CRATE) && g.tok(q + 3).kind() == k::SEMI {
            l.insert(g.tok(q + 2).payload());
        }
        q = if matches!(t.kind(), k::LP | k::LB | k::LC) {
            close(g, q)
        } else {
            q
        } + 1;
    }
    l
}

impl Reader<'_> {
    pub(crate) fn say(&mut self, q: u32, lint: u8, m: String) {
        self.found.push((q, lint, m));
    }
    fn file(&mut self, a: u32, b: u32) {
        let g = self.g;
        // The first in the list is the root.
        let root = g.cut(a).is_some_and(|c| c.file.at == 0);
        let old = g.edition_of(a);
        // `given`: the end of what the last macro is given, where attributes may belong to anything.
        let (mut around, mut q, mut given) = (vec![], a, a);
        while q < b {
            while around.last().is_some_and(|e| *e <= q) {
                around.pop();
            }
            let (t, n) = (g.tok(q), g.tok(q + 1));
            self.spell(q, around.last().copied());
            match t.kind() {
                k::HASH if n.kind() == k::LB || n == k::BANG && g.tok(q + 2).kind() == k::LB => {
                    if n.kind() == k::LB {
                        if let Some(e) = cut_out(g, q, around.last().copied().unwrap_or(b)) {
                            q = e.max(q + 1);
                            continue;
                        }
                    }
                    if q >= given {
                        self.attribute(q, root && around.is_empty());
                    }
                }
                k::LC if q >= given && hollow(g, q) => {
                    q = close(g, q) + 1;
                    continue;
                }
                k::LP | k::LB | k::LC => around.push(close(g, q)),
                k::IDENT | k::MACID | k::LIFE => {
                    if self.void == Some(t.payload()) {
                        self.void_returned(q);
                    }
                    self.keyword(q, old, q < given);
                }
                k::PATH if old == "2015" && g.tok(q + 1).kind() == k::IDENT => self.absolute(q, q + 1),
                k::KW => {
                    self.word(q, old);
                    if t == kw(s::EXTERN) && q >= given {
                        self.foreign(q, old);
                    }
                }
                _ => {}
            }
            // The text of a macro is only looked at for keywords.
            if t.kind() == k::MACID && t.payload() == s::MACRO_RULES && n == k::BANG {
                let body = collect::call_group(g, q);
                let e = close(g, body);
                self.defined.push(q + 2);
                for p in q + 2..e {
                    if matches!(g.tok(p).kind(), k::IDENT | k::MACID | k::LIFE) {
                        self.keyword(p, old, true);
                    }
                }
                if old < "2021" {
                    for p in body + 1..e {
                        if self.before_or(p, e) {
                            self.say(
                                p,
                                l::rust_2021_incompatible_or_patterns,
                                "the meaning of the `pat` fragment \
                                specifier is changing in Rust 2021, which may affect this macro"
                                    .into(),
                            );
                        }
                    }
                }
                q = e;
            } else if t.kind() == k::MACID && n == k::BANG {
                let p = collect::call_group(g, q);
                if matches!(g.tok(p).kind(), k::LP | k::LB | k::LC) {
                    given = given.max(close(g, p));
                }
            }
            q += 1;
        }
    }
    fn word(&mut self, q: u32, old: &str) {
        let g = self.g;
        let n = g.tok(q + 1);
        match g.tok(q).payload() {
            s::FN if n.kind() == k::IDENT && g.tok(q + 2) == k::LT => self.lifetimes(q + 2, q, true),
            s::IMPL if n == k::LT && g.item_at(q) => self.lifetimes(q + 1, q, false),
            s::FOR if n == k::LT => self.of_pointer(q + 1),
            s::ASYNC if g.lint.wants(l::closure_returning_async_block) => self.block_of_closure(q),
            s::USE if old == "2015" && g.item_at(q) => {
                if n.kind() == k::LC {
                    let (mut p, e) = (q + 2, close(g, q + 1));
                    while p < e {
                        self.absolute(p, p);
                        p = g.skip_field(p, e);
                    }
                } else if n != k::PATH {
                    self.absolute(q + 1, q + 1);
                }
            }
            _ => {}
        }
    }

    /// Is there a `$x:pat` at `q` that a `|` may follow? Since 2021 this is part of the pattern.
    fn before_or(&self, q: u32, end: u32) -> bool {
        let g = self.g;
        let is_pat = g.tok(q) == odd::DOLLAR
            && g.tok(q + 2) == k::COLON
            && g.tok(q + 3).kind() == k::IDENT
            && g.name(g.tok(q + 3).payload()) == "pat";
        if !is_pat {
            return false;
        }
        let mut p = q + 4;
        while p < end && g.tok(p).kind() == k::RP {
            p += 1;
            if matches!(g.tok(p), k::PLUS | k::STAR | odd::QUEST) {
                p += 1;
            }
        }
        p < end && g.tok(p) == k::OR
    }

    /// An `extern` at `q`.
    fn foreign(&mut self, q: u32, old: &str) {
        let g = self.g;
        let n = g.tok(q + 1);
        if n == kw(s::CRATE) {
            return;
        }
        if n.kind() != k::STR {
            self.say(q, l::missing_abi, "`extern` declarations without an explicit ABI are deprecated".into());
        }
        let block = if n.kind() == k::STR { q + 2 } else { q + 1 };
        if g.tok(block).kind() == k::LC && g.tok(q - 1) != kw(s::UNSAFE) && old != "2024" {
            self.say(q, l::missing_unsafe_on_extern, "extern blocks should be unsafe".into());
        }
    }

    // ------------------------------------------------------------ lifetimes
    /// The lifetimes in the list at `q` of the item at `item`.
    fn lifetimes(&mut self, q: u32, item: u32, of_fn: bool) {
        let g = self.g;
        let (e, end) = (angles(g, q), extent(g, item, u32::MAX));
        // Where the head of an impl ends, or the parameters of a fn: only there an unnamed one would do.
        let mut head = e;
        while !matches!(g.tok(head).kind(), k::LC | k::SEMI | k::EOF | k::ARROW) && g.tok(head) != kw(s::WHERE) {
            if of_fn && g.tok(head).kind() == k::LP {
                head = close(g, head) + 1;
                break;
            }
            head += 1;
        }
        self.count(q, e, head, end);
    }
    /// The same for `for<'a> fn(..) -> ..`.
    fn of_pointer(&mut self, q: u32) {
        let g = self.g;
        let e = angles(g, q);
        let mut p = e;
        while g.tok(p) == kw(s::UNSAFE) || g.tok(p) == kw(s::EXTERN) || g.tok(p).kind() == k::STR {
            p += 1;
        }
        if g.tok(p) != kw(s::FN) || g.tok(p + 1).kind() != k::LP {
            return;
        }
        let head = close(g, p + 1) + 1;
        let mut end = head;
        if g.tok(head) == k::ARROW {
            while !matches!(g.tok(end).kind(), k::COMMA | k::SEMI | k::RP | k::RB | k::RC | k::EQ | k::EOF) {
                end = if matches!(g.tok(end).kind(), k::LP | k::LB) {
                    close(g, end)
                } else {
                    end
                } + 1;
            }
        }
        self.count(q, e, head, end);
    }
    /// How often is each lifetime of the list `q..e` named up to `end`, and is it before `head`?
    fn count(&mut self, q: u32, e: u32, head: u32, end: u32) {
        let g = self.g;
        let mut p = q + 1;
        while p < e - 1 {
            while g.tok(p) == k::HASH {
                p = close(g, p + 1) + 1;
            }
            let t = g.tok(p);
            if t.kind() == k::LIFE && !g.name(t.payload()).trim_start_matches('\'').starts_with('_') {
                let uses: Vec<u32> = (q + 1..end).filter(|i| *i != p && g.tok(*i) == t).collect();
                // One in `impl Trait` has to have a name.
                let named = uses.len() == 1
                    && (e..uses[0]).any(|i| g.tok(i) == kw(s::IMPL))
                    && !g.feature("anonymous_lifetime_in_impl_trait");
                let name = format!("'{}", g.name(t.payload()).trim_start_matches('\''));
                let bound = g.tok(p + 1) == k::COLON;
                if uses.is_empty() && !bound {
                    self.say(p, l::unused_lifetimes, format!("lifetime parameter `{name}` never used"));
                }
                if uses.len() == 1 && !bound && !named && (e..head).contains(&uses[0]) {
                    self.say(p, l::single_use_lifetimes, format!("lifetime parameter `{name}` only used once"));
                }
            }
            p = g.skip_field(p, e - 1);
        }
    }

    // ------------------------------------------------------------ later editions
    /// `within`: in the text of a macro.
    fn keyword(&mut self, q: u32, old: &str, within: bool) {
        let g = self.g;
        let t = g.tok(q);
        let n = g.name(t.payload()).trim_start_matches('\'');
        let (lint, year) = match n {
            "async" | "await" | "try" | "dyn" if old == "2015" => (l::keyword_idents_2018, "2018"),
            "gen" if old != "2024" => (l::keyword_idents_2024, "2024"),
            _ => return,
        };
        // In front of a trait it is one already.
        let is_type = n == "dyn"
            && (matches!(g.tok(q + 1).kind(), k::IDENT | k::PATH | k::LIFE | k::LP) || g.tok(q + 1) == kw(s::FOR));
        // `$gen` is no use of the word, and `'r#gen` one that stays.
        let raw = if t.kind() == k::LIFE {
            g.src[g.offset(q)..].starts_with(b"'r#")
        } else {
            g.is_raw(q)
        };
        if is_type || raw || n == "dyn" && within || g.tok(q - 1) == odd::DOLLAR {
            return;
        }
        self.say(q, lint, format!("`{n}` is a keyword in the {year} edition"));
    }
    /// The path at `at`, whose first name is at `q`, begins at the root of the crate.
    fn absolute(&mut self, at: u32, q: u32) {
        let g = self.g;
        let t = g.tok(q);
        // What is before `::` belongs to the path.
        if at < q && matches!(g.tok(at - 1).kind(), k::IDENT | k::GT | k::SHR)
            || at < q
                && matches!(g.tok(at - 1), x if x == kw(s::CRATE) || x == kw(s::SELF) || x == kw(s::SUPER)
                    || x == kw(s::SELFTY))
        {
            return;
        }
        if t.kind() != k::IDENT && t != k::STAR || t.kind() == k::IDENT && self.crates.contains(&t.payload()) {
            return;
        }
        self.say(
            at,
            l::absolute_paths_not_starting_with_crate,
            "absolute paths must start with `self`, `super`, `crate`, or an external crate name in the 2018 edition"
                .into(),
        );
    }

    // ------------------------------------------------------------ attributes
    fn attribute(&mut self, q: u32, root: bool) {
        let g = self.g;
        let inner = g.tok(q + 1) == k::BANG;
        let at = q + 1 + inner as u32;
        let e = close(g, at);
        if g.tok(at + 1).kind() != k::IDENT {
            return;
        }
        let n = g.name(g.tok(at + 1).payload());
        if n == "doc" {
            self.doc_attribute(at + 2, inner && root);
        }
        if n == "proc_macro_derive" {
            self.derive_helpers(at + 2);
        }
        if n == "diagnostic" && g.tok(at + 2) == k::PATH {
            self.message(at + 3, e);
        }
        if matches!(n, "no_mangle" | "export_name" | "link_section") && g.edition_of(q) != "2024" {
            self.say(at + 1, l::unsafe_attr_outside_unsafe, "unsafe attribute used without unsafe".into());
        }
        if ONCE.contains(&n) && self.repeated(q, n) {
            self.say(q, l::unused_attributes, "unused attribute".into());
        }
        if matches!(n, "allow" | "expect" | "warn" | "deny" | "forbid") {
            self.level_attribute(q, at + 2, n, inner && root);
        }
        if n == "repr" && g.tok(at + 2).kind() == k::LP && g.tok(at + 3).kind() == k::RP {
            self.say(q, l::unused_attributes, "unused attribute".into());
        }
        if n == "doc" {
            self.aliases(q);
        }
        if CRATE_ONLY.contains(&n) {
            if !inner {
                self.say(
                    q,
                    l::unused_attributes,
                    format!("crate-level attribute should be an inner attribute: add an exclamation mark: `#![{n}]`"),
                );
            }
            if inner && !root {
                self.say(
                    q,
                    l::unused_attributes,
                    format!("the `#![{n}]` attribute can only be used at the crate root"),
                );
            }
            return;
        }
        if n == "cfg_attr" && g.tok(e - 1).kind() == k::RP && g.tok(e - 2) == k::COMMA {
            let first = g.skip_field(at + 3, e - 1);
            if first >= e - 1 {
                self.say(q, l::unused_attributes, "`#[cfg_attr]` does not expand to any attributes".into());
            }
        }
        if inner || !matches!(n, "inline" | "cold" | "path" | "macro_use") {
            return;
        }
        // What it is of.
        let mut p = e + 1;
        while g.tok(p) == k::HASH && g.tok(p + 1).kind() == k::LB {
            p = close(g, p + 1) + 1;
        }
        while g.tok(p).kind() == k::KW && matches!(g.tok(p).payload(), s::PUB | s::UNSAFE | s::ASYNC) {
            p += 1;
        }
        let t = g.tok(p);
        if n == "inline"
            && t == kw(s::FN)
            && !self.without_body(p)
            && !(at + 2..e).any(|q| g.name_at(q) == Some("never"))
            && self.has_symbol(p)
        {
            return self.say(q, l::unused_attributes, "`#[inline]` is ignored on externally exported functions".into());
        }
        let on = if t.kind() == k::MACID && t.payload() == s::MACRO_RULES && matches!(n, "path" | "macro_use") {
            "macro defs"
        } else if n == "cold" && t == kw(s::STRUCT) {
            "structs"
        } else if n == "inline" && t == kw(s::FN) && self.without_body(p) {
            if self.in_trait(q) {
                "required trait methods"
            } else {
                "foreign functions"
            }
        } else {
            return;
        };
        self.say(at + 1, l::unused_attributes, format!("the `{n}` attribute cannot be used on {on}"));
    }
    /// The attributes of one item that end before `q`, the last first: where the bracket of each opens.
    fn before(&self, mut q: u32) -> Vec<u32> {
        let (g, inner, mut l) = (self.g, self.g.tok(q + 1) == k::BANG, vec![]);
        while g.tok(q - 1).kind() == k::RB {
            let at = open(g, q - 1);
            let hash = at - 1 - inner as u32;
            if g.tok(hash) != k::HASH || inner && g.tok(at - 1) != k::BANG {
                break;
            }
            l.push(at);
            q = hash;
        }
        l
    }
    /// Does an attribute before the one at `q` have the name `n` too?
    fn repeated(&self, q: u32, n: &str) -> bool {
        let g = self.g;
        // What is behind the name in the bracket at `at`; for `used`, which has two kinds.
        let args = |at: u32| (at + 2..close(g, at)).find_map(|q| g.name_at(q)).unwrap_or("linker");
        let at = q + 1 + (g.tok(q + 1) == k::BANG) as u32;
        self.before(q)
            .into_iter()
            .any(|a| self.named(a) == Some(n) && (n != "used" || args(a) == args(at)))
    }
    /// The name of the attribute whose bracket opens at `at`, also in `unsafe(..)`.
    fn named(&self, at: u32) -> Option<&str> {
        let g = self.g;
        g.name_at(if g.tok(at + 1) == kw(s::UNSAFE) { at + 3 } else { at + 1 })
    }
    /// Does the fn at `q` have an attribute that gives it a symbol of its own?
    fn has_symbol(&self, mut q: u32) -> bool {
        let g = self.g;
        while g.tok(q - 1).kind() != k::RB {
            if matches!(g.tok(q - 1).kind(), k::SEMI | k::RC | k::LC | k::EOF) {
                return false;
            }
            q -= 1;
        }
        self.before(q).into_iter().any(|a| match self.named(a) {
            Some("no_mangle" | "export_name") => true,
            Some("linkage") => g.tok(a + 3).kind() == k::STR && g.lit_str(a + 3).trim_matches('"') == "external",
            _ => false,
        })
    }
    /// `#[allow(..)]` at `q`, with its list at `list`; `krate`: it is one of the whole crate.
    fn level_attribute(&mut self, q: u32, list: u32, n: &str, krate: bool) {
        let g = self.g;
        if g.tok(list).kind() != k::LP {
            return;
        }
        let end = close(g, list);
        if list + 1 == end || g.name_at(list + 1) == Some("reason") && g.tok(list + 2) == k::EQ {
            return self.say(q, l::unused_attributes, "unused attribute".into());
        }
        if krate {
            return;
        }
        let of_crate = |q: &u32| {
            matches!(
                g.name_at(*q),
                Some("non_ascii_idents" | "uncommon_codepoints" | "confusable_idents" | "mixed_script_confusables")
            ) && matches!(g.tok(*q - 1).kind(), k::LP | k::COMMA)
        };
        if let Some(p) = (list + 1..end).find(of_crate) {
            self.say(
                p,
                l::unused_attributes,
                format!("{n}({}) is ignored unless specified at crate level", g.name(g.tok(p).payload())),
            );
        }
    }
    /// Does `#[doc(alias = "x")]` at `q` say what it or one before it has said?
    fn aliases(&mut self, q: u32) {
        let at = q + 1 + (self.g.tok(q + 1) == k::BANG) as u32;
        let mine = self.aliases_in(at);
        if mine.is_empty() {
            return;
        }
        let mut seen: Vec<u32> = self
            .before(q)
            .into_iter()
            .filter(|a| self.named(*a) == Some("doc"))
            .flat_map(|a| self.aliases_in(a))
            .map(|p| self.g.tok(p))
            .collect();
        for p in mine {
            if seen.contains(&self.g.tok(p)) {
                self.say(p, l::unused_attributes, "doc alias is duplicated".into());
            }
            seen.push(self.g.tok(p));
        }
    }
    /// The texts of `alias = ".."` and `alias("..", "..")` in the bracket at `at`.
    fn aliases_in(&self, at: u32) -> Vec<u32> {
        let g = self.g;
        let (mut q, end, mut l) = (at + 3, close(g, at), vec![]);
        while q + 2 < end {
            if g.name_at(q) == Some("alias") {
                let z = if g.tok(q + 1).kind() == k::LP {
                    close(g, q + 1)
                } else {
                    q + 3
                };
                l.extend((q + 2..z).filter(|p| g.tok(*p).kind() == k::STR));
                q = z;
            }
            q += 1;
        }
        l
    }
    fn without_body(&self, mut q: u32) -> bool {
        while !matches!(self.g.tok(q).kind(), k::SEMI | k::LC | k::EOF) {
            q = if matches!(self.g.tok(q).kind(), k::LP | k::LB) {
                close(self.g, q)
            } else {
                q
            } + 1;
        }
        self.g.tok(q).kind() == k::SEMI
    }
    fn in_trait(&self, mut q: u32) -> bool {
        // To the brace around, and what stands before it.
        while self.g.tok(q).kind() != k::LC && self.g.tok(q).kind() != k::EOF {
            q -= 1;
            if matches!(self.g.tok(q).kind(), k::RC | k::RP | k::RB) {
                q = open(self.g, q) - 1;
            }
        }
        while !matches!(self.g.tok(q - 1).kind(), k::SEMI | k::RC | k::RB | k::LC | k::EOF) {
            q -= 1;
            if self.g.tok(q) == kw(s::TRAIT) {
                return true;
            }
        }
        false
    }

    // ------------------------------------------------------------ macros
    fn macros(&mut self) {
        let g = self.g;
        // How often a name occurs, in the files and in what macros have made.
        let mut names: HashMap<u32, u32> = HashMap::new();
        for (a, b) in regions(g, true) {
            for q in a..b {
                let t = g.tok(q);
                if !matches!(t.kind(), k::IDENT | k::MACID) {
                    continue;
                }
                *names.entry(t.payload()).or_default() += 1;
            }
        }
        let defined = std::mem::take(&mut self.defined);
        let mut times: HashMap<u32, u32> = HashMap::new();
        for q in &defined {
            *times.entry(g.tok(*q).payload()).or_default() += 1;
        }
        for q in defined {
            let n = g.tok(q).payload();
            if names.get(&n) != times.get(&n)
                || g.name(n).starts_with('_')
                || collect::item_attr(g, q - 2, "macro_export").is_some()
                || collect::item_attr(g, q - 2, "macro_use").is_some()
            {
                continue;
            }
            self.say(q, l::unused_macros, format!("unused macro definition: `{}`", g.name(n)));
        }
    }
}
