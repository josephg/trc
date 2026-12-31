//! Writes the expansion of a rule: its tokens, with what the variables stand for. fragment.rs puts those there.
use super::*;

/// Which fragment of a variable the writer is at: it is within the first `depth` of the repetitions around it, and at
/// this entry of the next list of `Matched`.
#[derive(Clone, Copy, Default)]
struct Spot {
    depth: u32,
    index: u32,
}

/// A repetition that the writer is in.
struct Round {
    number: u32,
    /// How many there are.
    of: u32,
}

/// The lists of a writer, kept from one expansion to the next.
#[derive(Default)]
pub(super) struct Lists {
    /// Of each variable.
    spots: Vec<Spot>,
    /// Around the step that is written, from the outermost.
    rounds: Vec<Round>,
}

/// Writes what `rule` of `m` makes of the call that was matched last.
struct Writer<'x, 'g> {
    x: &'x mut X<'g>,
    m: &'x Macro,
    rule: &'x Rule,
    lists: Lists,
}

impl X<'_> {
    /// Writes the expansion that has been begun.
    pub(super) fn write(&mut self, m: &Macro, rule: &Rule) {
        let mut lists = std::mem::take(&mut self.lists);
        lists.rounds.clear();
        lists.spots.clear();
        lists.spots.resize(rule.variables.len(), Spot::default());
        let mut writer = Writer { x: self, m, rule, lists };
        writer.steps(0..rule.puts.len());
        self.lists = writer.lists;
    }
    /// What is beside the token at `q` of the macro's body when it is written; see also `expand_marked`.
    pub(super) fn own(&self, m: &Macro, q: u32) -> Side {
        let nth = match m.ctxs.len() {
            0 => return Side::place(q),
            1 => 0,
            _ => {
                let context = self.g.ctx(q);
                m.ctxs.iter().position(|x| *x == context).unwrap()
            }
        };
        Side {
            origin: Origin::Body(Context(self.space.start + 2 * nth as u32)),
            is_raw: self.g.is_raw(q),
        }
    }
    /// Copies tokens of the arguments as they are.
    pub(super) fn copy(&mut self, tokens: Range<u32>) {
        let g = self.g;
        let (from, n) = (tokens.start, tokens.len() as u32);
        self.need(n);
        if n == 0 {
            return;
        }
        self.meet(g.tok(from));
        if n == 1 {
            self.set(self.space.pos, norm(g.tok(from)), self.from(from));
            if self.lines {
                self.came(self.space.pos, from, 1);
            }
            self.space.pos += 1;
        } else if from < X0 || self.marks {
            self.set_all(from, n, |i| Side::place(from + i));
        } else {
            self.set_all(from, n, |i| g.side_of(from + i));
        }
    }
    /// Closes the bracket written at `start + at`.
    pub(super) fn close(&mut self, at: u32, t: u32) {
        self.own1(t);
        let open = self.space.start + at;
        let inside = self.space.pos - 1 - open;
        self.g.toks.set(open as usize, tok(self.g.tok(open).kind(), inside));
    }
    /// Token `t` is about to be written: does it make the one before the name of a macro?
    #[inline]
    pub(super) fn meet(&mut self, t: u32) {
        if t == k::BANG && self.space.pos > self.space.start {
            let last = self.g.tok(self.space.pos - 1);
            if last.kind() == k::IDENT {
                self.g.toks.set(self.space.pos as usize - 1, last + (k::MACID - k::IDENT));
            }
        }
    }
}

impl Writer<'_, '_> {
    fn steps(&mut self, steps: Range<usize>) {
        let rule = self.rule;
        let mut i = steps.start;
        while i < steps.end {
            match &rule.puts[i] {
                Put::Run(run) => self.run(run.clone()),
                Put::Open { kind, close } => {
                    let close = *close as usize;
                    self.brackets(i, *kind, close);
                    i = close;
                }
                Put::Close(_) => unreachable!(),
                Put::Crate(q) => {
                    self.token(kw(self.m.dollar), *q);
                    if self.x.lines {
                        self.x.came(self.x.space.pos - 1, q - 1, 1);
                    }
                }
                Put::Fragment(tokens) => self.x.flat(tokens.start, tokens.end, Some(self.m)),
                Put::Variable(id, placing) => self.variable(i, *id, *placing),
                Put::Repeat { end, separator, variables } => {
                    self.repeat(i, *end as usize, *separator, variables);
                    i = *end as usize;
                    continue;
                }
                Put::Count { variable, depth, at } => self.count(*variable, *depth, *at),
                Put::Index { depth, at } => {
                    let number = self.round("index", *depth, *at).number;
                    self.token(tok(k::INT, number), *at);
                }
                Put::Len { depth, at } => {
                    let of = self.round("len", *depth, *at).of;
                    self.token(tok(k::INT, of), *at);
                }
                Put::Concat { at } => self.concat(*at),
            }
            i += 1;
        }
    }
    /// Writes `t` as the token at `q` of the macro's body.
    fn token(&mut self, t: u32, q: u32) {
        self.x.need(1);
        let side = self.x.own(self.m, q);
        self.x.push(t, side);
    }
    /// Copies tokens of the macro's body.
    fn run(&mut self, run: Range<u32>) {
        let (x, m) = (&mut *self.x, self.m);
        let g = x.g;
        let (from, n) = (run.start, run.len() as u32);
        x.need(n);
        x.meet(g.tok(from));
        if m.ctxs.len() == 1 {
            let side = Side::body(Context(x.space.start));
            x.set_all(from, n, |_| side);
            if g.syms.raws.load(Relaxed) != 0 {
                for q in self.rule.raws(g).iter().filter(|q| run.contains(q)) {
                    let at = x.space.pos - (run.end - q);
                    g.side.set(at as usize, Side { is_raw: true, ..side }.pack());
                }
            }
        } else {
            for i in 0..n {
                x.set(x.space.pos + i, g.tok(from + i), x.own(m, from + i));
            }
            if x.lines {
                x.came(x.space.pos, from, n);
            }
            x.space.pos += n;
        }
    }
    /// Writes the bracket of step `i`, what is in it, and its partner, step `close`.
    fn brackets(&mut self, i: usize, kind: u32, close: usize) {
        let at = self.x.space.pos - self.x.space.start;
        self.x.own1(kind);
        self.steps(i + 1..close);
        let Put::Close(token) = self.rule.puts[close] else {
            unreachable!()
        };
        self.x.close(at, token);
        if self.x.lines {
            // Where the brackets are in the macro, what is in them tells.
            let open = match &self.rule.puts[i + 1] {
                Put::Run(tokens) | Put::Fragment(tokens) => tokens.start - 1,
                Put::Crate(q) => q - 2,
                _ => return,
            };
            let t = self.x.g.tok(open);
            if opens(t) {
                self.x.came(self.x.space.start + at, open, 1);
                self.x.came(self.x.space.pos - 1, open + t.payload(), 1);
            }
        }
    }
    /// What variable `id` stands for where the writer is, if that is no repetition any more.
    fn captured(&self, id: VarId) -> Option<Captured> {
        let Spot { depth, index } = self.lists.spots[id.0 as usize];
        (depth == self.rule[id].depth).then(|| self.x.matcher.matched.fragments(id)[index as usize])
    }
    /// Step `i` puts variable `id` there.
    fn variable(&mut self, i: usize, id: VarId, placing: Placing) {
        let g = self.x.g;
        let kind = self.rule[id].kind;
        let Some(captured) = self.captured(id) else {
            fail(
                self.place_of(i),
                format!("variable `{}` is still repeating at this depth", g.name(self.rule[id].name)),
            )
        };
        let Placing::Code(place) = placing else {
            return self.x.fragment(captured, kind, placing);
        };
        self.check_place(i, kind, captured, place);
        // A statement is no expression, also if it is made of one.
        if kind == Fragment::Stmt && i == 0 {
            self.is_no_expression(i, kind);
        }
        self.x.fragment(captured, kind, placing);
        if kind == Fragment::Stmt && self.wants_semi(i, captured) {
            self.x.own1(k::SEMI);
        }
    }
    /// Is a fragment of this kind an error where step `i` puts it?
    fn check_place(&mut self, i: usize, kind: Fragment, captured: Captured, place: Place) {
        let g = self.x.g;
        if place.is_unfit {
            // At the start it depends on what the call is.
            if i == 0 && kind == Fragment::Path {
                self.is_no_expression(i, kind);
            } else {
                let q = self.place_of(i);
                let known = (g.tok(q) == odd::DOLLAR).then(|| misfit::why(g, q, kind)).flatten();
                if let Some(known) = known {
                    crate::fail::syntax(q, known);
                }
                fail(q, format!("cannot use a `{}` macro fragment here", g.frag_name(kind)));
            }
        }
        let first = captured.start.at();
        let is_path = |t: u32| matches!(t.kind(), k::IDENT | k::KW | k::PATH | k::LT | k::SHL | k::NTO | k::MACID);
        if place.is_trait && !is_path(g.tok(first)) {
            crate::fail::syntax(self.place_of(i), "expected identifier, found metavariable");
        }
        if place.is_compared && kind.is_expr() {
            let mut skim = skim(g);
            skim.expr(first, false);
            if skim.is_comparison {
                fail(first, "comparison operators cannot be chained");
            }
        }
    }
    /// The expansion begins with a fragment, by step `i`, that is none.
    fn is_no_expression(&mut self, i: usize, kind: Fragment) {
        self.x.unfit = Some(Unfit { first: self.x.space.pos, variable: self.place_of(i), kind });
    }
    /// Step `i` has written a statement. It ends with that, also without a `;`: is one needed to say so? An expression
    /// that is the last one may be the value of the block.
    fn wants_semi(&self, i: usize, Captured { start, end }: Captured) -> bool {
        let g = self.x.g;
        let next = self.rule.puts.get(i + 1);
        let is_last = matches!(next, None | Some(Put::Close(_)));
        let ends_itself = || {
            (start.at()..end.at())
                .rev()
                .find(|q| g.tok(*q).kind() != k::NTC)
                .is_some_and(|q| matches!(g.tok(q).kind(), k::RC | k::SEMI))
        };
        (!is_last && !ends_itself() || g.is_let(start.at()))
            && !matches!(next, Some(Put::Run(run)) if g.tok(run.start) == k::SEMI)
    }
    /// Writes the steps behind `i` up to `end` as often as `variables` say.
    fn repeat(&mut self, i: usize, end: usize, separator: Option<u32>, variables: &[VarId]) {
        let g = self.x.g;
        let mut number = None;
        // Those that repeat here: where they were, and their first entry in the next list.
        let mut repeated = Vec::with_capacity(variables.len());
        for &id in variables {
            let (variable, spot) = (&self.rule[id], self.lists.spots[id.0 as usize]);
            if spot.depth == variable.depth {
                continue;
            }
            let rounds = self.x.matcher.matched.rounds(variable, spot.depth)[spot.index as usize];
            if let Some(number) = number.filter(|number| *number != rounds.number) {
                fail(
                    self.place_of(i),
                    format!(
                        "meta-variable `{}` repeats {} times, but another repeats {number} times",
                        g.name(variable.name),
                        rounds.number
                    ),
                );
            }
            number = Some(rounds.number);
            repeated.push((id, spot, rounds.first));
        }
        let Some(of) = number else {
            fail(
                self.place_of(i),
                "attempted to repeat an expression containing no syntax variables \
                matched as repeating at this depth",
            )
        };
        for number in 0..of {
            if let Some(separator) = separator.filter(|_| number != 0) {
                for q in separator..separator + g.glued(separator, g.tok(separator)).tokens {
                    self.x.need(1);
                    self.x.meet(g.tok(q));
                    self.token(norm(g.tok(q)), q);
                }
            }
            for &(id, spot, first) in &repeated {
                self.lists.spots[id.0 as usize] = Spot { depth: spot.depth + 1, index: first + number };
            }
            self.lists.rounds.push(Round { number, of });
            self.steps(i + 1..end);
            self.lists.rounds.pop();
        }
        for (id, spot, _) in repeated {
            self.lists.spots[id.0 as usize] = spot;
        }
    }
    /// `${count(..)}`: how often the variable repeats, `depth` repetitions out from the innermost.
    fn count(&mut self, id: VarId, depth: u32, at: u32) {
        let (variable, spot) = (&self.rule[id], self.lists.spots[id.0 as usize]);
        if spot.depth == variable.depth {
            fail(at, "`count` can not be placed inside the innermost repetition");
        }
        let matched = &self.x.matcher.matched;
        // As deep as it goes through the first ones.
        let (mut top, mut i) = (spot.depth, spot.index);
        while top + 1 < variable.depth {
            let rounds = matched.rounds(variable, top)[i as usize];
            if rounds.number == 0 {
                break;
            }
            i = rounds.first;
            top += 1;
        }
        let most = top - spot.depth;
        if depth > most {
            fail(at, format!("depth parameter of meta-variable expression `count` must be less than {}", most + 1));
        }
        let mut all = matched.rounds(variable, spot.depth)[spot.index as usize];
        for within in spot.depth + 1..variable.depth - depth {
            let rounds = &matched.rounds(variable, within)[all.first as usize..(all.first + all.number) as usize];
            all = Rounds {
                first: rounds.first().map_or(0, |rounds| rounds.first),
                number: rounds.iter().map(|rounds| rounds.number).sum(),
            };
        }
        self.token(tok(k::INT, all.number), at);
    }
    /// The repetition that `${what(depth)}` is about.
    fn round(&self, what: &str, depth: u32, at: u32) -> &Round {
        let rounds = &self.lists.rounds;
        if depth as usize >= rounds.len() {
            let error = if rounds.is_empty() {
                format!(
                    "meta-variable expression `{what}` with depth parameter must be called inside \
                    of a macro repetition"
                )
            } else {
                format!("depth parameter of meta-variable expression `{what}` must be less than {}", rounds.len())
            };
            fail(at, error);
        }
        &rounds[rounds.len() - 1 - depth as usize]
    }
    /// `${concat(..)}` and `${concat_str(..)}`, whose name is at `p`.
    #[cold]
    fn concat(&mut self, p: u32) {
        let g = self.x.g;
        let mut text: Vec<u8> = vec![];
        let (mut q, close) = (p + 2, p + 1 + g.tok(p + 1).payload());
        while q < close {
            let is_variable = g.tok(q) == odd::DOLLAR;
            q += is_variable as u32;
            let t = if is_variable {
                self.concatenated(q)
            } else {
                Some(g.tok(q))
            };
            match t.map(|t| (t.kind(), t.payload())) {
                Some((k::STR, sym)) => text.extend(str_bytes(g.lit(sym), 0)),
                Some((k::IDENT | k::KW | k::MACID, sym)) => text.extend(g.name(sym).as_bytes()),
                Some((k::INT, value)) if is_variable => text.extend(value.to_string().bytes()),
                Some((k::INTBIG, sym)) if is_variable => {
                    let digits = g.lit(sym);
                    let length = digits.iter().take_while(|c| c.is_ascii_alphanumeric() || **c == b'_').count();
                    if int_lit(&g.src, *g.syms.names.row(sym as usize) as usize).is_some_and(|x| x.1 != 0) {
                        fail(q, "integer metavariables of `${concat(..)}` must not be suffixed");
                    }
                    text.extend(&digits[..length]);
                }
                Some((k::FLOAT, _)) => fail(q, "floats are not supported as metavariables of `${concat(..)}`"),
                _ => fail(q, "metavariables of `${concat(..)}` must be of type `ident`, `literal` or `tt`"),
            }
            q += 2;
        }
        let t = if g.name(g.tok(p).payload()) == "concat_str" {
            tok(k::STR, g.new_str(&text))
        } else {
            let name = String::from_utf8_lossy(&text).into_owned();
            let Some(sym) = g.new_name(&name) else {
                fail(p, format!("`${{concat(..)}}` is not generating a valid identifier: `{name}`"))
            };
            tok(if sym < NKW { k::KW } else { k::IDENT }, sym)
        };
        self.token(t, p);
    }
    /// The token that the variable named at `q` stands for in a `${concat(..)}`, if that takes such a one.
    fn concatenated(&self, q: u32) -> Option<u32> {
        let g = self.x.g;
        let name = norm(g.tok(q)).payload();
        let (id, variable) = self.rule.each_variable().find(|(_, v)| v.name == name).unwrap();
        let Some(Captured { start, end }) = self.captured(id) else {
            fail(q, "`${concat(...)}` variable is still repeating at this depth")
        };
        let mut t = g.tok(start.at());
        if matches!(t.kind(), k::IDENT | k::KW) && g.is_raw(start.at()) {
            fail(q, "`${concat(..)}` currently does not support raw identifiers");
        }
        // Invisible brackets around a literal.
        if t.kind() == k::NTO && t.payload() == 2 {
            t = g.tok(start.at() + 1);
        } else if end != Edge::new(start.at() + 1, Used::Nothing) {
            return None;
        }
        let is_number = matches!(t.kind(), k::INT | k::INTBIG | k::FLOAT);
        match variable.kind {
            Fragment::Ident | Fragment::Literal => Some(t),
            Fragment::Tt if !is_number => Some(t),
            _ => None,
        }
    }
    /// Where step `i`, a variable or a repetition, is written in the macro.
    #[cold]
    fn place_of(&self, i: usize) -> u32 {
        let (g, m, rule) = (self.x.g, self.m, self.rule);
        let call = g.tok(self.x.space.start);
        let Some(number) = m.rules.iter().position(|other| std::ptr::eq(other, rule)) else {
            return call;
        };
        let behind = |q: u32| q + g.tok(q).payload() + 1;
        let mut p = m.open + 1;
        for _ in 0..number {
            // `(..) => {..};`
            p = behind(behind(p) + 1) + 1;
        }
        let body = behind(p) + 1;
        if m.open == 0 || g.tok(body - 1) != k::FATARROW {
            return call;
        }
        let is_repeat = |put: &Put| matches!(put, Put::Repeat { .. });
        let wants_repeat = is_repeat(&rule.puts[i]);
        let is_same =
            |put: &&Put| is_repeat(put) == wants_repeat && matches!(put, Put::Repeat { .. } | Put::Variable(..));
        let before = rule.puts[..i].iter().filter(is_same).count();
        let begins = |q: &u32| {
            g.tok(*q) == odd::DOLLAR
                && if wants_repeat {
                    g.tok(q + 1).kind() == k::LP
                } else {
                    let name = norm(g.tok(q + 1)).payload();
                    rule.variables.iter().any(|v| v.name == name)
                }
        };
        (body..behind(body)).filter(begins).nth(before).unwrap_or(call)
    }
}
