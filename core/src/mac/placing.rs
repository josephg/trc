//! How the fragments of a rule are put where it uses them: whether they need invisible brackets to stay in one piece,
//! as far as the tokens around them tell. Decided once, when the macro is defined.
use super::*;

/// Where a rule uses a variable.
#[derive(Clone, Copy, Debug)]
pub(super) enum Placing {
    /// Within the arguments of another macro: the fragment stays recognisable there.
    InCall,
    Code(Place),
}

/// What is known of a place in code. All of it is false where nothing is known.
#[derive(Clone, Copy, Default, Debug)]
pub(super) struct Place {
    /// An expression needs no brackets here.
    pub is_safe: bool,
    /// A statement may start here.
    pub may_begin: bool,
    /// It is, or may be, before a `;`.
    pub may_end: bool,
    /// What comes behind it, or before it, would be read as a part of it.
    pub needs_brackets: bool,
    /// Before a comparison.
    pub is_compared: bool,
    /// rustc never takes such a fragment here.
    pub is_unfit: bool,
    /// A pattern: a name alone is not the name of a new variable.
    pub is_pattern: bool,
    /// The trait of `<A as $t>::B`.
    pub is_trait: bool,
}

/// Kinds of tokens that may be beside a step.
#[derive(Clone, Copy, PartialEq)]
struct Kinds(u64);

impl Kinds {
    /// Nothing is known.
    const ANY: Kinds = Kinds(!0);
    const fn of(kinds: &[u32]) -> Kinds {
        let (mut all, mut i) = (0, 0);
        while i < kinds.len() {
            all |= 1 << kinds[i];
            i += 1;
        }
        Kinds(all)
    }
    /// That of `token`.
    fn token(token: u32) -> Kinds {
        Kinds(1 << token.kind())
    }
    const fn or(self, other: Kinds) -> Kinds {
        Kinds(self.0 | other.0)
    }
    /// Can it be nothing but one of `others`?
    fn is_within(self, others: Kinds) -> bool {
        self.0 & !others.0 == 0
    }
    /// Can it be one of `others`? If nothing is known, it can.
    fn may_be(self, others: Kinds) -> bool {
        self.0 & others.0 != 0
    }
    /// Can it be one of `others`, as far as something is known?
    fn is_seen(self, others: Kinds) -> bool {
        self != Kinds::ANY && self.may_be(others)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Beside {
    Before,
    Behind,
}

/// The steps of a writer, with the repetition around each.
struct Around<'a> {
    g: &'a G,
    rule: &'a Rule,
    repeats: Vec<Option<usize>>,
}

impl<'a> Around<'a> {
    fn new(g: &'a G, rule: &'a Rule) -> Self {
        let mut repeats = vec![None; rule.puts.len()];
        for (i, put) in rule.puts.iter().enumerate() {
            if let Put::Repeat { end, .. } = put {
                repeats[i + 1..*end as usize].fill(Some(i));
            }
        }
        Around { g, rule, repeats }
    }
    /// The end of repetition `repeat`, and what may be between two rounds of it: its separator, else what it begins or
    /// ends with, which is not looked at.
    fn repeat(&self, repeat: usize) -> (usize, Kinds) {
        let Put::Repeat { end, separator, .. } = &self.rule.puts[repeat] else {
            unreachable!()
        };
        (*end as usize, separator.map_or(Kinds::ANY, |q| Kinds::token(self.g.tok(q))))
    }
    /// What step `put` has at the side that is turned to a step which it is `side` of.
    fn edge(&self, put: &Put, side: Beside) -> Kinds {
        let is_behind = side == Beside::Behind;
        match put {
            Put::Run(run) => Kinds::token(self.g.tok(if is_behind { run.start } else { run.end - 1 })),
            Put::Open { kind, .. } => Kinds::token(*kind),
            Put::Close(token) => Kinds::token(*token),
            Put::Variable(variable, _) => match self.rule[*variable].kind {
                Fragment::Ident => Kinds::of(&[k::IDENT, k::KW]),
                Fragment::Lifetime => Kinds::of(&[k::LIFE]),
                Fragment::Literal if !is_behind => Kinds::of(&[k::INT]),
                Fragment::Block => Kinds::of(&[if is_behind { k::LC } else { k::RC }]),
                _ => Kinds::ANY,
            },
            _ => Kinds::ANY,
        }
    }
    /// What may come before step `i`.
    fn before(&self, i: usize) -> Kinds {
        match self.repeats[i] {
            None if i == 0 => Kinds::of(&[k::EOF]),
            Some(repeat) if i == repeat + 1 => self.repeat(repeat).1.or(self.before(repeat)),
            around if self.repeats[i - 1] != around => Kinds::ANY,
            _ => self.edge(&self.rule.puts[i - 1], Beside::Before),
        }
    }
    /// What may come behind step `i`.
    fn behind(&self, i: usize) -> Kinds {
        match self.repeats[i] {
            None if i + 1 == self.rule.puts.len() => Kinds::of(&[k::EOF]),
            Some(repeat) if i + 1 == self.repeat(repeat).0 => self.repeat(repeat).1.or(self.behind_repeat(repeat)),
            _ => self.edge(&self.rule.puts[i + 1], Beside::Behind),
        }
    }
    /// The same for a repetition as a whole. A variable behind it tells nothing.
    fn behind_repeat(&self, repeat: usize) -> Kinds {
        let end = self.repeat(repeat).0;
        match self.repeats[repeat] {
            None if end == self.rule.puts.len() => Kinds::of(&[k::EOF]),
            Some(outer) if end == self.repeat(outer).0 => self.repeat(outer).1.or(self.behind_repeat(outer)),
            _ => match &self.rule.puts[end] {
                Put::Variable(..) => Kinds::ANY,
                put => self.edge(put, Beside::Behind),
            },
        }
    }
    /// The last tokens of the step before `i`, if that copies some: how many there are, and the last.
    fn run_before(&self, i: usize) -> Option<(&Range<u32>, u32)> {
        match &self.rule.puts[i.checked_sub(1)?] {
            Put::Run(run) => Some((run, self.g.tok(run.end - 1))),
            _ => None,
        }
    }
    /// Is step `i`, a block, behind `unsafe` or a label? Both have a block that is written there.
    fn is_labelled(&self, i: usize) -> bool {
        let Some((run, last)) = self.run_before(i) else {
            return false;
        };
        if last != k::COLON {
            return last == kw(s::UNSAFE);
        }
        if run.len() > 1 {
            return self.g.tok(run.end - 2).kind() == k::LIFE;
        }
        i > 1 && matches!(self.rule.puts[i - 2], Put::Variable(label, _) if self.rule[label].kind == Fragment::Lifetime)
    }
    /// Is step `i` where an attribute has its name (which may be a `ty` that is a path): right behind `#[`, or behind
    /// the condition of a `#[cfg_attr(`?
    fn names_attribute(&self, i: usize) -> bool {
        let puts = &self.rule.puts;
        let ends = |i: usize, t: u32| matches!(&puts[i], Put::Run(run) if self.g.tok(run.end - 1) == t);
        let opens = |i: usize, t: u32| matches!(puts[i], Put::Open { kind, .. } if kind == t.kind());
        let hash = |i: usize| ends(i, k::HASH) || ends(i, k::BANG);
        i > 1 && opens(i - 1, k::LB) && hash(i - 2)
            || i > 4
                && ends(i - 1, k::COMMA)
                && opens(i - 2, k::LP)
                && ends(i - 3, tok(k::IDENT, s::CFG_ATTR))
                && opens(i - 4, k::LB)
                && hash(i - 5)
    }
    /// `place` with what the steps around step `i` tell, which puts a fragment of this kind there.
    fn place(&self, i: usize, kind: Fragment, mut place: Place) -> Place {
        const START: Kinds = Kinds::of(&[k::EOF, k::LC, k::RC, k::SEMI, k::FATARROW]);
        const BEFORE: Kinds = START.or(Kinds::of(&[k::LP, k::LB, k::COMMA, k::EQ, k::COLON]));
        const BEHIND: Kinds = Kinds::of(&[k::EOF, k::RP, k::RB, k::RC, k::COMMA, k::SEMI, k::FATARROW]);
        const CALLED: Kinds = Kinds::of(&[k::DOT, k::LP, k::LB]);
        let (before, behind) = (self.before(i), self.behind(i));
        place.is_safe = before.is_within(BEFORE) && behind.is_within(BEHIND);
        place.may_begin = before.may_be(START);
        place.may_end = behind.is_seen(Kinds::of(&[k::SEMI]));
        place.is_compared = behind.is_seen(Kinds::of(&[k::EQEQ, k::NE, k::LT, k::GT, k::LE, k::GE]));
        place.needs_brackets = match kind {
            // Behind a type in a statement a `{` is no struct literal.
            Fragment::Ty | Fragment::Path => {
                behind.is_seen(Kinds::of(&[k::LT, k::SHL, k::PATH]))
                    || behind.is_seen(Kinds::of(&[k::LC])) && !before.may_be(Kinds::of(&[k::SEMI, k::LC, k::RC]))
            }
            Fragment::Expr | Fragment::Expr2021 | Fragment::Literal => behind.may_be(CALLED),
            Fragment::Block => behind.is_seen(CALLED),
            Fragment::Pat | Fragment::PatParam => before.may_be(Kinds::of(&[k::AND, k::ANDAND, k::AT, k::KW])),
            _ => false,
        };
        let is_value = kind.is_expr() || kind == Fragment::Literal;
        // `$m!(..)` is a call, but not where there must be an expression.
        let is_callee = kind == Fragment::Path
            && (before == Kinds::of(&[k::EOF]) || before == Kinds::of(&[k::FATARROW]))
            && behind == Kinds::of(&[k::BANG]);
        // As the field in `$s.$e`; a `...` ends with that token, too.
        let is_field = is_value
            && before == Kinds::of(&[k::DOT])
            && !self
                .run_before(i)
                .is_some_and(|(run, _)| run.len() > 1 && self.g.tok(run.end - 2) == k::DOT2);
        place.is_unfit |= is_callee
            || is_field
            || kind == Fragment::Block && self.is_labelled(i)
            || (is_value || kind.is_pat() || kind == Fragment::Block) && self.names_attribute(i);
        place
    }
}

impl Rule {
    /// Looks around each variable that the writer has in code.
    pub(super) fn place_variables(&mut self, g: &G) {
        let around = Around::new(g, self);
        let places: Vec<(usize, Place)> = (0..self.puts.len())
            .filter_map(|i| match self.puts[i] {
                Put::Variable(variable, Placing::Code(place)) => Some((i, around.place(i, self[variable].kind, place))),
                _ => None,
            })
            .collect();
        for (i, found) in places {
            if let Put::Variable(_, Placing::Code(place)) = &mut self.puts[i] {
                *place = found;
            }
        }
    }
    /// The fragments that the matcher takes and the writer does not use. What they are is not looked at then, though it
    /// has to be Rust.
    pub(super) fn find_unused(&mut self) {
        let is_used = |id: VarId| {
            self.puts.iter().any(|put| match put {
                Put::Variable(used, _) => *used == id,
                Put::Run(_) | Put::Open { .. } | Put::Close(_) | Put::Repeat { .. } | Put::Crate(_) => false,
                // Which ones these name is not looked at.
                Put::Fragment(_) | Put::Count { .. } | Put::Index { .. } | Put::Len { .. } | Put::Concat { .. } => true,
            })
        };
        let matters =
            |kind: Fragment| kind.is_expr() || matches!(kind, Fragment::Item | Fragment::Block | Fragment::Ty);
        self.unused = self
            .each_variable()
            .filter(|(id, variable)| matters(variable.kind) && !is_used(*id))
            .map(|(id, _)| id)
            .collect();
    }
}
