//! Matches the arguments of a call against a rule.
use super::*;

/// Where a matched fragment begins or ends: before a token, or within a `>>`, `>=` or `>>=` of which it has a part.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Edge(u32);

impl Edge {
    const ONE: u32 = 1 << 31;
    const TWO: u32 = 1 << 30;
    pub fn new(at: u32, used: Used) -> Edge {
        debug_assert!(at < Self::TWO, "no position: {at:#x}");
        Edge(
            at | match used {
                Used::Nothing => 0,
                Used::One => Self::ONE,
                Used::Two => Self::ONE | Self::TWO,
            },
        )
    }
    /// The token.
    pub fn at(self) -> u32 {
        self.0 & !(Self::ONE | Self::TWO)
    }
    /// How much of the token is before this place.
    pub fn used(self) -> Used {
        if self.0 & Self::ONE == 0 {
            Used::Nothing
        } else if self.0 & Self::TWO == 0 {
            Used::One
        } else {
            Used::Two
        }
    }
}

/// What a variable stands for.
#[derive(Clone, Copy, Debug)]
pub(super) struct Captured {
    pub start: Edge,
    pub end: Edge,
}

/// The rounds of a repetition: which entries of the next list are of it, or of the fragments.
#[derive(Clone, Copy, Debug)]
pub(super) struct Rounds {
    pub first: u32,
    pub number: u32,
}

/// What the variables of a rule stand for in a call.
#[derive(Default)]
pub(super) struct Matched {
    /// Of each variable all fragments, one after the other.
    fragments: Vec<Vec<Captured>>,
    /// For each repetition around a variable, from the outermost: how often it goes round, each time that it is come
    /// to. Those of a variable begin at `Variable::lists`.
    rounds: Vec<Vec<Rounds>>,
}

impl Matched {
    pub fn fragments(&self, id: VarId) -> &[Captured] {
        &self.fragments[id.0 as usize]
    }
    /// The rounds of repetition `depth` around `variable`.
    pub fn rounds(&self, variable: &Variable, depth: u32) -> &[Rounds] {
        &self.rounds[(variable.lists + depth) as usize]
    }
    /// Empties the lists that `rule` needs; the others stay for larger rules.
    fn begin(&mut self, rule: &Rule) {
        fn empty<T>(lists: &mut Vec<Vec<T>>, number: usize) {
            if lists.len() < number {
                lists.resize_with(number, Vec::new);
            }
            lists[..number].iter_mut().for_each(Vec::clear);
        }
        empty(&mut self.fragments, rule.variables.len());
        empty(&mut self.rounds, rule.lists as usize);
    }
    fn add(&mut self, rule: &Rule, what: What) {
        match what {
            What::Begins => {}
            What::Takes(variable, captured) => self.fragments[variable.0 as usize].push(captured),
            What::Enters(repeat) => {
                let Repeat { depth, variables } = &rule[repeat];
                for id in variables {
                    let variable = &rule[*id];
                    let first = if depth + 1 == variable.depth {
                        self.fragments(*id).len()
                    } else {
                        self.rounds(variable, depth + 1).len()
                    };
                    self.rounds[(variable.lists + depth) as usize].push(Rounds { first: first as u32, number: 0 });
                }
            }
            What::GoesRound(repeat) => {
                let Repeat { depth, variables } = &rule[repeat];
                for id in variables {
                    let rounds = &mut self.rounds[(rule[*id].lists + depth) as usize];
                    rounds.last_mut().unwrap().number += 1;
                }
            }
        }
    }
}

/// An event on the way through a rule, by its number.
#[derive(Clone, Copy, PartialEq)]
struct EventId(u32);

#[derive(Clone, Copy)]
struct Event {
    /// The one before it on the same way.
    before: EventId,
    what: What,
}

#[derive(Clone, Copy)]
enum What {
    /// The first event of all ways.
    Begins,
    Takes(VarId, Captured),
    Enters(RepeatId),
    GoesRound(RepeatId),
}

/// One way to match what was read so far: the step that is next, and the last event.
#[derive(Clone, Copy)]
struct Way {
    step: u32,
    last: EventId,
}

impl Way {
    fn next(self) -> Way {
        self.to(self.step + 1)
    }
    fn to(self, step: u32) -> Way {
        Way { step, ..self }
    }
}

/// The arguments, and how far they are read.
struct Reading<'g> {
    g: &'g G,
    skim: Skim<'g, false>,
    q: u32,
    end: u32,
}

impl Reading<'_> {
    fn is_at_end(&self) -> bool {
        self.q == self.end
    }
    /// The next token, as rules have it.
    fn sign(&self) -> Sign {
        if self.is_at_end() {
            Sign { is: k::EOF, tokens: 0 }
        } else {
            self.g.glued(self.q, self.g.rawed(norm(self.skim.t(self.q)), self.q))
        }
    }
    /// The same if nothing of it is used up.
    #[inline]
    fn whole_sign(&self) -> Sign {
        if self.is_at_end() {
            Sign { is: k::EOF, tokens: 0 }
        } else {
            self.g.glued(self.q, self.g.rawed(norm(self.g.tok(self.q)), self.q))
        }
    }
    /// Does a step that wants one token take `t`, which is the next?
    #[inline]
    fn takes(&self, take: Take, t: u32) -> bool {
        match take {
            Take::Token(x) => x == t || x & t.kind() == k::STR && self.g.same_doc(x, t) || same_word(x, t),
            Take::Name { name, at } => {
                let name = self.g.rawed(name, at);
                name == t || same_word(name, t)
            }
            Take::Open(kind) => kind == t.kind(),
            _ => false,
        }
    }
    fn may_take(&self, kind: Fragment) -> bool {
        !self.is_at_end() && self.skim.starts(kind, self.q)
    }
    /// Reads a fragment, which may begin or end within a token.
    fn fragment(&mut self, kind: Fragment) -> Captured {
        let start = Edge::new(self.q, self.skim.used);
        if kind == Fragment::Tt && self.skim.used != Used::Nothing {
            self.pass(1);
        } else {
            self.q = self.skim.frag(kind, self.q);
        }
        Captured { start, end: Edge::new(self.q, self.skim.used) }
    }
    /// Goes behind `tokens` tokens, the first of which may be used up in part.
    fn pass(&mut self, tokens: u32) {
        self.skim.used = Used::Nothing;
        self.q += tokens;
    }
}

/// How it ends to go on while there is only one way.
enum Alone {
    /// The rule fits, or it does not.
    Decided(bool),
    /// There are several ways from here, or a token is used up in part.
    GoesOn,
}

/// How many ways are at the end of the rule at the end of the arguments: one has to be.
#[derive(Clone, Copy)]
enum Ends {
    Never,
    /// By its last event.
    Once(EventId),
    Often,
}

/// Matches calls. Its lists are kept from one to the next.
#[derive(Default)]
pub(super) struct Matcher {
    pub matched: Matched,
    /// Where the rule that got furthest did not match. Whoever tries several rules sets it before the first.
    pub farthest: u32,
    /// After an error: which step of a rule was looked at last.
    seen: Option<u32>,
    /// The ways that are left, and those behind the next token.
    ways: Vec<Way>,
    next_ways: Vec<Way>,
    /// Those that have come to a fragment.
    waiting: Vec<Way>,
    /// What happened on all ways.
    events: Vec<Event>,
    /// Those on the way that led to the end, the last one first.
    path: Vec<EventId>,
}

impl Matcher {
    /// Matches the arguments `given` of the call at `call` against one rule, like rustc: all ways at once, but only one
    /// of them may meet a fragment. If the rule fits, `matched` has what its variables stand for.
    pub fn fits(&mut self, g: &G, rule: &Rule, given: Range<u32>, call: u32) -> bool {
        self.run::<false>(g, rule, given, call)
    }
    /// The rule that takes most of `given`, and the step of it that does not fit, each by its number. For an error,
    /// once it is known that none fits.
    #[cold]
    pub fn stuck(&mut self, g: &G, rules: &[Rule], given: Range<u32>, call: u32) -> Option<no_rule::Stuck> {
        let mut best = None;
        let mut farthest = None;
        for (number, rule) in rules.iter().enumerate() {
            (self.seen, self.farthest) = (None, given.start);
            if self.run::<true>(g, rule, given.clone(), call) {
                return None;
            }
            if farthest.is_none_or(|farthest| self.farthest > farthest) {
                farthest = Some(self.farthest);
                best = self.seen.map(|step| no_rule::Stuck { rule: number, step: step as usize });
            }
        }
        best
    }
    /// `LOOKS`: after an error, to find in `seen` the step at which it ends.
    fn run<const LOOKS: bool>(&mut self, g: &G, rule: &Rule, given: Range<u32>, call: u32) -> bool {
        let mut reading = Reading { g, skim: skim(g), q: given.start, end: given.end };
        let begin = EventId(0);
        self.events.clear();
        self.events.push(Event { before: begin, what: What::Begins });
        self.ways.clear();
        self.ways.push(Way { step: 0, last: begin });
        loop {
            if !LOOKS && self.ways.len() == 1 && reading.skim.used == Used::Nothing {
                if let Alone::Decided(fits) = self.go_alone(rule, &mut reading) {
                    return fits;
                }
            }
            let Sign { is: t, tokens } = reading.sign();
            let ends = self.step::<LOOKS>(rule, &reading, t);
            if reading.is_at_end() {
                match ends {
                    Ends::Never => self.farthest = reading.q,
                    Ends::Once(last) => self.collect(rule, last),
                    Ends::Often => fail(call, "ambiguity: multiple successful parses"),
                }
                return matches!(ends, Ends::Once(_));
            }
            match (self.next_ways.len(), &self.waiting[..]) {
                (0, []) => {
                    self.farthest = self.farthest.max(reading.q);
                    return false;
                }
                (_, []) => {
                    std::mem::swap(&mut self.ways, &mut self.next_ways);
                    reading.pass(tokens);
                }
                (0, &[way]) => {
                    let Take::Fragment(kind, variable) = rule.takes[way.step as usize] else {
                        unreachable!()
                    };
                    let captured = reading.fragment(kind);
                    let last = self.event(way.last, What::Takes(variable, captured));
                    self.ways.push(Way { last, ..way.next() });
                }
                _ => fail(call, "local ambiguity when calling macro: multiple parsing options"),
            }
        }
    }
    /// While there is only one way, it needs no lists.
    fn go_alone(&mut self, rule: &Rule, reading: &mut Reading) -> Alone {
        let mut way = self.ways[0];
        loop {
            let Sign { is: t, tokens } = reading.whole_sign();
            match rule.takes[way.step as usize] {
                Take::Fragment(kind, variable) if reading.may_take(kind) => {
                    let captured = reading.fragment(kind);
                    way.last = self.event(way.last, What::Takes(variable, captured));
                    if reading.skim.used != Used::Nothing {
                        way = way.next();
                        break;
                    }
                }
                take @ (Take::Token(_) | Take::Name { .. } | Take::Open(_) | Take::Fragment(..)) => {
                    if !reading.takes(take, t) {
                        self.farthest = self.farthest.max(reading.q);
                        return Alone::Decided(false);
                    }
                    reading.q += tokens;
                }
                Take::Separator(x) if x != t => way = way.next(),
                Take::End => {
                    let fits = reading.is_at_end();
                    if fits {
                        self.collect(rule, way.last);
                    } else {
                        self.farthest = self.farthest.max(reading.q);
                    }
                    return Alone::Decided(fits);
                }
                _ => break,
            }
            way = way.next();
        }
        self.ways[0] = way;
        Alone::GoesOn
    }
    /// Takes all ways up to the next token `t`, or behind it.
    fn step<const LOOKS: bool>(&mut self, rule: &Rule, reading: &Reading, t: u32) -> Ends {
        let mut ends = Ends::Never;
        self.next_ways.clear();
        self.waiting.clear();
        while let Some(mut way) = self.ways.pop() {
            loop {
                if LOOKS {
                    self.look(rule, way.step);
                }
                match rule.takes[way.step as usize] {
                    take @ (Take::Token(_) | Take::Name { .. } | Take::Open(_)) => {
                        if reading.takes(take, t) {
                            self.next_ways.push(way.next());
                        }
                        break;
                    }
                    Take::Fragment(kind, _) => {
                        if reading.may_take(kind) {
                            self.waiting.push(way);
                        }
                        break;
                    }
                    Take::Repeat { id, behind, is_optional } => {
                        way.last = self.event(way.last, What::Enters(id));
                        if is_optional {
                            self.ways.push(way.to(behind));
                        }
                        way.last = self.event(way.last, What::GoesRound(id));
                        way = way.next();
                    }
                    Take::Again { id, first, is_once } => {
                        self.ways.push(way.next());
                        if is_once {
                            break;
                        }
                        way.last = self.event(way.last, What::GoesRound(id));
                        way = way.to(first);
                    }
                    Take::Separator(x) => {
                        // Not once more: behind `AfterSeparator`.
                        self.ways.push(way.to(way.step + 2));
                        if x == t {
                            self.next_ways.push(way.next());
                        }
                        break;
                    }
                    Take::AfterSeparator { id, first } => {
                        way.last = self.event(way.last, What::GoesRound(id));
                        way = way.to(first);
                    }
                    Take::End => {
                        if reading.is_at_end() {
                            ends = match ends {
                                Ends::Never => Ends::Once(way.last),
                                _ => Ends::Often,
                            };
                        }
                        break;
                    }
                }
            }
        }
        ends
    }
    fn event(&mut self, before: EventId, what: What) -> EventId {
        self.events.push(Event { before, what });
        EventId(self.events.len() as u32 - 1)
    }
    /// Like rustc: the last way that is left at each token tells what is expected there, but not that the end is.
    fn look(&mut self, rule: &Rule, step: u32) {
        let is_last = self.ways.is_empty() && !matches!(rule.takes[step as usize], Take::End);
        if self.seen.is_none() || is_last {
            self.seen = Some(step);
        }
    }
    /// Puts together what the variables stand for on the way whose last event is `last`.
    fn collect(&mut self, rule: &Rule, last: EventId) {
        self.matched.begin(rule);
        self.path.clear();
        let mut id = last;
        while id != EventId(0) {
            self.path.push(id);
            id = self.events[id.0 as usize].before;
        }
        for id in self.path.iter().rev() {
            self.matched.add(rule, self.events[id.0 as usize].what);
        }
    }
}

#[test]
fn an_edge_keeps_what_is_used() {
    for used in [Used::Nothing, Used::One, Used::Two] {
        let edge = Edge::new((1 << 30) - 1, used);
        assert_eq!((edge.at(), edge.used()), ((1 << 30) - 1, used));
    }
}
