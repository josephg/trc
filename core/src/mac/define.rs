//! Reads the rules of a macro. All that can be wrong with them by themselves is found here, as in rustc.
use super::*;

/// Where a definition is: its name, the bracket that opens its rules, and the token behind it.
#[derive(Clone, Copy)]
pub struct Definition {
    pub name: u32,
    pub open: u32,
    pub after: u32,
}

/// The `macro_rules!` at `p`.
pub fn rules(g: &G, p: u32) -> Definition {
    let (name, open) = (g.tok(p + 2), p + 3);
    if name.kind() != k::IDENT {
        crate::fail::syntax(p + 2, "expected identifier");
    }
    if !is_bracket(g.tok(open)) {
        crate::fail::syntax(open, "expected one of `(`, `[`, or `{`");
    }
    let mut after = g.behind_tree(open);
    if g.tok(open).kind() != k::LC {
        if g.tok(after) != k::SEMI {
            crate::fail::syntax(after, "expected `;`");
        }
        after += 1;
    }
    Definition { name: name.payload(), open, after }
}

/// The `macro` at `p`.
pub fn decl(g: &G, p: u32) -> Definition {
    let (name, open) = (g.tok(p + 1), p + 2);
    if name.kind() != k::IDENT {
        crate::fail::syntax(p + 1, "expected identifier");
    }
    let mut after = g.behind_tree(open);
    match g.tok(open).kind() {
        k::LC => {}
        // `macro name(..) {..}`
        k::LP if g.tok(after).kind() == k::LC => after = g.behind_tree(after),
        k::LP => crate::fail::syntax(after, "expected `{`"),
        _ => crate::fail::syntax(open, "expected one of `(` or `{`"),
    }
    Definition { name: name.payload(), open, after }
}

/// Does a visible bracket open here?
pub fn is_bracket(t: u32) -> bool {
    matches!(t.kind(), k::LP | k::LB | k::LC)
}

/// The macro `name`, whose rules are between `open` and its partner. `depth`: see `Macro`.
pub fn define(g: &G, name: u32, open: u32, defined_in: DefinedIn, depth: u32) -> Macro {
    let mut m = Macro::new(name, Native::No, depth, defined_in);
    m.open = open;
    m.dollar = if in_prelude(open) {
        g.crates[0].dollar
    } else {
        g.crate_at(open).dollar
    };
    let is_new = g.tok(open - 2) == kw(s::MACRO);
    // `macro name(..) { .. }` is a rule without brackets around it.
    let is_bare = is_new && g.tok(open).kind() == k::LP;
    let (mut p, end) = if is_bare {
        (open, g.behind_tree(open))
    } else {
        (open + 1, open + g.tok(open).payload())
    };
    if p == end {
        fail(open, "macros must contain at least one rule");
    }
    while p < end {
        if !is_bracket(g.tok(p)) {
            p = behind_other_rule(g, p, end);
            continue;
        }
        let mut reader = Reader { g, rule: Rule::default(), body: 0 };
        let close = p + g.tok(p).payload();
        reader.matcher(p + 1, close, &mut vec![]);
        reader.rule.takes.push(Take::End);
        reader.rule.check_behind(g, p);
        let body = if is_bare {
            close + 1
        } else {
            if g.tok(close + 1) != k::FATARROW {
                crate::fail::syntax(close + 1, "expected `=>`");
            }
            close + 2
        };
        if !is_bare && body >= end || !is_bracket(g.tok(body)) {
            fail(body, "macro rhs must be delimited");
        }
        let close = body + g.tok(body).payload();
        reader.body = body;
        reader.body(body + 1..close, false, &mut vec![]);
        let mut rule = reader.rule;
        rule.find_unused();
        rule.place_variables(g);
        m.rules.push(rule);
        p = close + 1;
        if p < end {
            let (sign, error) = if is_new {
                (k::COMMA, "expected `,` between macro rules")
            } else {
                (k::SEMI, "expected `;` between macro rules")
            };
            if g.tok(p) != sign {
                crate::fail::syntax(p, error);
            }
            p += 1;
        }
        m.note_written(g, body + 1..close);
    }
    if m.ctxs.is_empty() {
        m.ctxs.push(None);
    }
    m
}

/// Behind the rule for attributes or derives at `p`, `attr(..) {..} => {..}`. No attribute finds such a rule, so its
/// use is an error.
fn behind_other_rule(g: &G, mut p: u32, end: u32) -> u32 {
    let kind = [("attr", "macro_attr", "attributes"), ("derive", "macro_derive", "derives")]
        .into_iter()
        .find(|x| g.tok(p).kind() == k::IDENT && g.name(g.tok(p).payload()) == x.0);
    match kind {
        None => crate::fail::syntax(p, "expected macro matcher"),
        Some((_, feature, _)) if g.feature(feature) => {}
        Some((_, _, what)) => fail(p, format!("`macro_rules!` {what} are unstable")),
    }
    p += 1;
    while p < end && g.tok(p) != k::SEMI {
        p = g.behind_tree(p);
    }
    p + 1
}

impl Macro {
    /// Notes what a rule writes, as far as others ask for it: these are its tokens.
    fn note_written(&mut self, g: &G, body: Range<u32>) {
        for q in body.clone() {
            let t = g.tok(q);
            if g.item_kw(q) {
                self.items = true;
            }
            if t.kind() == k::MACID {
                self.calls_named |= g.tok(q - 1) == odd::DOLLAR;
                if t.payload() == s::MACRO_RULES {
                    self.defines = true;
                } else if !self.calls.contains(&t.payload()) {
                    self.calls.push(t.payload());
                }
            }
        }
        if body.end >= X0 {
            for q in body {
                let context = g.ctx(q);
                if !self.ctxs.contains(&context) {
                    self.ctxs.push(context);
                }
            }
        }
    }
}

/// Makes a rule from its tokens.
struct Reader<'g> {
    g: &'g G,
    rule: Rule,
    /// The bracket that opens what is written.
    body: u32,
}

/// What a `$` in the part of a rule that writes begins.
enum Dollar {
    Repeat,
    Variable(VarId),
    Crate,
    /// `$$`
    Dollar,
    /// `${..}`
    Expression,
    /// A token like others.
    Nothing,
}

impl Reader<'_> {
    /// What is behind the brackets of the `$(..)` at `q`: the separator, the sign that says how often, and the token
    /// after it.
    fn repeat_signs(&self, q: u32) -> (Option<u32>, u32, u32) {
        let g = self.g;
        let is_sign = |t| matches!(t, k::STAR | k::PLUS | odd::QUEST);
        let first = g.behind_tree(q + 1);
        if is_sign(g.tok(first)) {
            return (None, g.tok(first), first + 1);
        }
        let second = first + g.glued(first, g.tok(first)).tokens;
        if opens(g.tok(first)) || closes(g.tok(first)) || !is_sign(g.tok(second)) {
            crate::fail::syntax(first, "expected one of: `*`, `+`, or `?`");
        }
        if g.tok(second) == odd::QUEST {
            fail(first, "the `?` macro repetition operator does not take a separator");
        }
        (Some(first), g.tok(second), second + 1)
    }

    // ------------------------------------------------------------ what is matched
    /// Reads the matcher in `q..end`. `around`: the repetitions around it.
    fn matcher(&mut self, mut q: u32, end: u32, around: &mut Vec<RepeatId>) {
        let g = self.g;
        while q < end {
            let t = g.tok(q);
            if let Some(behind) = self.comment(q, end) {
                q = behind;
            } else if t == odd::DOLLAR && g.tok(q + 1).kind() == k::LP {
                q = self.matched_repeat(q, around);
            } else if t == odd::DOLLAR && q + 1 < end {
                q = self.matched_variable(q, end, around);
            } else if is_bracket(t) {
                let close = q + t.payload();
                self.rule.takes.push(Take::Open(t.kind()));
                self.matcher(q + 1, close, around);
                self.rule.takes.push(Take::Token(g.tok(close)));
                q = close + 1;
            } else if t == odd::SUFFIX {
                crate::fail::unsupported(q, "unsupported: a literal with a suffix in the pattern of a macro");
            } else {
                let Sign { is: t, tokens } = g.glued(q, t);
                self.rule
                    .takes
                    .push(if norm(t).kind() == k::IDENT && g.syms.raws.load(Relaxed) != 0 {
                        Take::Name { name: norm(t), at: q }
                    } else if t.kind() == k::NTO {
                        // No token of a call is like that.
                        Take::Token(u32::MAX)
                    } else {
                        Take::Token(norm(t))
                    });
                q += tokens;
            }
        }
    }
    /// Documentation comments match nothing: the token behind the one at `q`.
    fn comment(&self, q: u32, end: u32) -> Option<u32> {
        let g = self.g;
        if g.tok(q) != k::HASH {
            return None;
        }
        let open = q + 1 + (g.tok(q + 1) == k::BANG) as u32;
        let text = open + 3;
        let is_comment = text < end
            && g.tok(open).kind() == k::LB
            && g.tok(text).kind() == k::STR
            && g.lit(g.tok(text).payload())[0] == b'/';
        if !is_comment {
            return None;
        }
        if matches!(self.rule.takes.last(), Some(Take::Fragment(kind, _)) if behind::is_open_ended(*kind)) {
            fail(q, "a fragment is followed by a documentation comment, which is not allowed");
        }
        Some(open + 5)
    }
    /// The `$(..)` at `q`; returns the token behind.
    fn matched_repeat(&mut self, q: u32, around: &mut Vec<RepeatId>) -> u32 {
        let g = self.g;
        let (separator, sign, after) = self.repeat_signs(q);
        let id = RepeatId(self.rule.repeats.len() as u32);
        self.rule.repeats.push(Repeat { depth: around.len() as u32, variables: vec![] });
        let at = self.rule.takes.len();
        // Its place, until it is known where it ends.
        self.rule.takes.push(Take::End);
        around.push(id);
        self.matcher(q + 2, q + 1 + g.tok(q + 1).payload(), around);
        around.pop();
        let first = at as u32 + 1;
        if let Some(separator) = separator {
            self.rule
                .takes
                .push(Take::Separator(g.glued(separator, norm(g.tok(separator))).is));
            self.rule.takes.push(Take::AfterSeparator { first, id });
        } else {
            if self.is_nullable(at + 1) {
                fail(q + 1, "repetition matches empty token tree");
            }
            self.rule.takes.push(Take::Again { first, id, is_once: sign == odd::QUEST });
        }
        let behind = self.rule.takes.len() as u32;
        self.rule.takes[at] = Take::Repeat { behind, id, is_optional: sign != k::PLUS };
        after
    }
    /// The `$name:kind` or `$crate` at `q`; returns the token behind.
    fn matched_variable(&mut self, q: u32, end: u32, around: &[RepeatId]) -> u32 {
        let g = self.g;
        let name = norm(g.tok(q + 1));
        if !matches!(name.kind(), k::IDENT | k::KW) {
            crate::fail::syntax(q + 1, "expected identifier or `(` after `$`");
        }
        if name == kw(s::CRATE) {
            self.rule.takes.push(Take::Token(name));
            return q + 2;
        }
        let kind = norm(g.tok(q + 3));
        if q + 3 >= end || g.tok(q + 2) != k::COLON || !matches!(kind.kind(), k::IDENT | k::KW) {
            fail(q, "missing fragment specifier");
        }
        let Some(kind) = Fragment::named(kind.payload()).filter(|_| kind.kind() == k::IDENT) else {
            fail(q + 3, format!("invalid fragment specifier `{}`", g.name(kind.payload())))
        };
        let (name, written_by) = (name.payload(), g.ctx(q + 1));
        if self.rule.variables.iter().any(|v| v.name == name && v.written_by == written_by) {
            fail(q + 1, "duplicate matcher binding");
        }
        let id = VarId(self.rule.variables.len() as u32);
        let depth = around.len() as u32;
        self.rule.variables.push(Variable {
            name,
            written_by,
            kind: self.kind_by_edition(kind, q),
            depth,
            lists: self.rule.lists,
        });
        self.rule.lists += depth;
        for repeat in around {
            self.rule.repeats[repeat.0 as usize].variables.push(id);
        }
        self.rule.takes.push(Take::Fragment(self.rule[id].kind, id));
        q + 4
    }
    /// Until 2021 a `pat` had no `|` outside of brackets, and until 2024 an `expr` did not begin with `const` or `_`.
    fn kind_by_edition(&self, kind: Fragment, q: u32) -> Fragment {
        let is_before = |edition: &str| !in_prelude(q) && self.g.edition_of(q) < edition;
        match kind {
            Fragment::Pat if is_before("2021") => Fragment::PatParam,
            Fragment::Expr if is_before("2024") => Fragment::Expr2021,
            _ => kind,
        }
    }
    /// Can everything from step `i` on match nothing?
    fn is_nullable(&self, mut i: usize) -> bool {
        let takes = &self.rule.takes;
        while i < takes.len() {
            match takes[i] {
                Take::Fragment(Fragment::Vis, _) => i += 1,
                Take::Repeat { behind, is_optional, .. } => {
                    let behind = behind as usize;
                    if !is_optional && !takes[i + 1..behind].iter().all(Self::may_be_nothing) {
                        return false;
                    }
                    i = behind;
                }
                _ => return false,
            }
        }
        true
    }
    fn may_be_nothing(take: &Take) -> bool {
        matches!(
            take,
            Take::Fragment(Fragment::Vis, _)
                | Take::Repeat { .. }
                | Take::Again { .. }
                | Take::Separator(_)
                | Take::AfterSeparator { .. }
        )
    }

    // ------------------------------------------------------------ what is written
    /// The variable whose name is at `q`. Names from two expansions are two variables, as with `let`.
    fn variable(&self, q: u32) -> Option<VarId> {
        let name = norm(self.g.tok(q));
        if !matches!(name.kind(), k::IDENT | k::KW) {
            return None;
        }
        let mut same = self.rule.each_variable().filter(|(_, v)| v.name == name.payload());
        let (first, _) = same.next()?;
        if same.next().is_none() {
            return Some(first);
        }
        let context = self.g.ctx(q);
        self.rule
            .each_variable()
            .find(|(_, v)| v.name == name.payload() && v.written_by == context)
            .map(|(id, _)| id)
    }
    /// Are there only tokens to copy in `tokens`?
    fn is_plain(&self, mut tokens: Range<u32>) -> bool {
        tokens.all(|q| self.g.tok(q) != odd::DOLLAR && self.g.tok(q).kind() != k::NTO)
    }
    /// What the `$` at `q` begins.
    fn dollar(&self, q: u32, end: u32) -> Dollar {
        let g = self.g;
        if q + 1 >= end {
            return Dollar::Nothing;
        }
        let next = g.tok(q + 1);
        if next.kind() == k::LP {
            return Dollar::Repeat;
        }
        if let Some(variable) = self.variable(q + 1) {
            return Dollar::Variable(variable);
        }
        match next.kind() {
            _ if next == kw(s::CRATE) => Dollar::Crate,
            _ if next == odd::DOLLAR => Dollar::Dollar,
            k::LC => Dollar::Expression,
            k::IDENT | k::MACID | k::KW | k::NTO => Dollar::Nothing,
            _ if !g.own(q) => Dollar::Nothing,
            k::LB => crate::fail::syntax(q + 1, "expected `(` or `{`, found `[`"),
            _ => crate::fail::syntax(q + 1, "expected an identifier behind `$`"),
        }
    }
    /// The tokens `run` are copied as they are.
    fn copied(&mut self, run: Range<u32>) {
        if !run.is_empty() {
            self.rule.puts.push(Put::Run(run));
        }
    }
    /// Reads the tokens `body` of what is written. `in_call`: they are in the arguments of a macro. Adds the variables
    /// in there to `used`.
    fn body(&mut self, body: Range<u32>, in_call: bool, used: &mut Vec<VarId>) {
        let g = self.g;
        let end = body.end;
        // What has not been written since is copied together.
        let mut run = body.start;
        let mut q = body.start;
        while q < end {
            let t = g.tok(q);
            if t == odd::DOLLAR {
                let dollar = self.dollar(q, end);
                if matches!(dollar, Dollar::Nothing) {
                    q += 1;
                    continue;
                }
                self.copied(run..q);
                (run, q) = match dollar {
                    // The second one is copied.
                    Dollar::Dollar => {
                        g.needs(q, Feature::MacroMetavarExpr);
                        (q + 1, q + 2)
                    }
                    dollar => {
                        let after = self.written_dollar(dollar, q, in_call, used);
                        (after, after)
                    }
                };
            } else if t.kind() == k::NTO {
                self.copied(run..q);
                let after = g.behind_tree(q);
                self.rule.puts.push(Put::Fragment(q..after));
                (run, q) = (after, after);
            } else if is_bracket(t) {
                let close = q + t.payload();
                if self.is_plain(q + 1..close) {
                    q = close + 1;
                    continue;
                }
                self.copied(run..q);
                let is_call = self.is_call(body.start, q);
                let at = self.rule.puts.len();
                self.rule.puts.push(Put::Open { kind: t.kind(), close: 0 });
                self.body(q + 1..close, in_call || is_call, used);
                self.rule.puts[at] = Put::Open { kind: t.kind(), close: self.rule.puts.len() as u32 };
                self.rule.puts.push(Put::Close(g.tok(close)));
                (run, q) = (close + 1, close + 1);
            } else {
                q += 1;
            }
        }
        self.copied(run..end);
    }
    /// Are in the bracket at `q` the arguments of a macro, or the rules of one being defined? What it belongs to begins
    /// at `start`.
    fn is_call(&self, start: u32, q: u32) -> bool {
        let g = self.g;
        let is_name = |q: u32| matches!(g.tok(q).kind(), k::MACID | k::IDENT | k::KW);
        q >= start + 2 && g.tok(q - 1) == k::BANG && is_name(q - 2)
            || q >= start + 3
                && is_name(q - 1)
                && g.tok(q - 2) == k::BANG
                && g.tok(q - 3) == tok(k::MACID, s::MACRO_RULES)
    }
    /// What the `$` at `q` begins is written, which is no token; returns the token behind.
    fn written_dollar(&mut self, dollar: Dollar, q: u32, in_call: bool, used: &mut Vec<VarId>) -> u32 {
        let g = self.g;
        match dollar {
            Dollar::Repeat => {
                let (separator, _, after) = self.repeat_signs(q);
                let at = self.rule.puts.len();
                self.rule.puts.push(Put::Repeat { end: 0, separator, variables: vec![] });
                let mut variables = vec![];
                self.body(q + 2..q + 1 + g.tok(q + 1).payload(), in_call, &mut variables);
                variables.sort_unstable();
                variables.dedup();
                variables.retain(|v| self.rule[*v].depth != 0);
                used.extend(&variables);
                self.rule.puts[at] = Put::Repeat { end: self.rule.puts.len() as u32, separator, variables };
                after
            }
            Dollar::Variable(variable) => {
                let placing = if in_call {
                    Placing::InCall
                } else {
                    Placing::Code(misfit::place(g, q, self.rule[variable].kind, self.body))
                };
                self.rule.puts.push(Put::Variable(variable, placing));
                used.push(variable);
                q + 2
            }
            Dollar::Crate => {
                self.rule.puts.push(Put::Crate(q + 1));
                q + 2
            }
            Dollar::Expression => {
                let close = q + 1 + g.tok(q + 1).payload();
                let put = self.expression(q + 2, close, used);
                self.rule.puts.extend(put);
                close + 1
            }
            Dollar::Dollar | Dollar::Nothing => unreachable!(),
        }
    }
    /// `${..}`, with `p..end` in the braces: `${ignore(..)}` writes nothing.
    #[cold]
    fn expression(&self, p: u32, end: u32, used: &mut Vec<VarId>) -> Option<Put> {
        let g = self.g;
        if g.tok(p).kind() != k::IDENT || p == end {
            crate::fail::syntax(p, "expected identifier");
        }
        let what = g.name(g.tok(p).payload());
        if g.tok(p + 1).kind() != k::LP || p + 1 == end {
            crate::fail::syntax(p, "expected `(`");
        }
        let close = p + 1 + g.tok(p + 1).payload();
        if close + 1 != end {
            crate::fail::syntax(close + 1, "unexpected trailing tokens");
        }
        let feature = if what.starts_with("concat") {
            Feature::MacroMetavarExprConcat
        } else {
            Feature::MacroMetavarExpr
        };
        g.needs(p, feature);
        let mut q = p + 2;
        let put = match what {
            "count" => {
                let variable = self.named_variable(&mut q, close);
                let mut depth = 0;
                if g.tok(q) == k::COMMA {
                    q += 1;
                    if q == close {
                        fail(p, "`count` followed by a comma must have an associated index indicating its depth");
                    }
                    depth = self.depth(&mut q, close);
                }
                used.push(variable);
                Some(Put::Count { variable, depth, at: p })
            }
            "ignore" => {
                used.push(self.named_variable(&mut q, close));
                None
            }
            "index" => Some(Put::Index { depth: self.depth(&mut q, close), at: p }),
            "len" => Some(Put::Len { depth: self.depth(&mut q, close), at: p }),
            "concat" | "concat_str" => {
                q = self.concatenated(p, close, used);
                Some(Put::Concat { at: p })
            }
            _ => fail(p, "unrecognized metavariable expression"),
        };
        if q != close {
            crate::fail::syntax(q, "unexpected trailing tokens");
        }
        put
    }
    /// The depth that a metavariable expression has at `q`, or 0 if its arguments end there.
    fn depth(&self, q: &mut u32, close: u32) -> u32 {
        if *q == close {
            return 0;
        }
        let t = self.g.tok(*q);
        if t.kind() == k::INTBIG {
            fail(*q, "only unsuffixes integer literals are supported in meta-variable expressions");
        }
        if t.kind() != k::INT {
            fail(*q, "meta-variable expression depth must be a literal");
        }
        *q += 1;
        t.payload()
    }
    /// The variable that a metavariable expression has at `q`.
    fn named_variable(&self, q: &mut u32, close: u32) -> VarId {
        if *q == close || self.g.tok(*q) != odd::DOLLAR {
            fail(*q, "meta-variables within meta-variable expressions must be referenced using a dollar sign");
        }
        *q += 2;
        self.variable(*q - 1)
            .unwrap_or_else(|| fail(*q - 1, "this is not a variable of the macro"))
    }
    /// Checks the arguments of the `${concat(..)}` whose name is at `p`; returns where they end.
    fn concatenated(&self, p: u32, close: u32, used: &mut Vec<VarId>) -> u32 {
        let g = self.g;
        let mut q = p + 2;
        let mut number = 0;
        loop {
            let t = g.tok(q);
            let is_name = || matches!(norm(t).kind(), k::IDENT | k::KW) || t.kind() == k::STR;
            if q < close && t == odd::DOLLAR {
                used.push(self.named_variable(&mut q, close));
            } else if q < close && is_name() && !g.is_raw(q) {
                q += 1;
            } else {
                crate::fail::syntax(q, "expected identifier or string literal");
            }
            number += 1;
            if q == close {
                break;
            }
            if g.tok(q) != k::COMMA {
                crate::fail::syntax(q, "expected comma");
            }
            q += 1;
        }
        if number < 2 {
            fail(p, "`concat` must have at least two elements");
        }
        q
    }
}
