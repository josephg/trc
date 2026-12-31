//! The lifetimes of one function as numbers, and what must hold between them. A type of the body is erased; here each
//! place and value gets one of its own in which every lifetime is a variable, and wherever a value goes from one to the
//! other the two types are related by their variance. rustc: `renumber`, `type_check`, `relate_tys`.
use super::formed::Implied;
use crate::steps::Spot;
use derust_body::door::Door;
use derust_body::told::LEFT_OUT;
use derust_traits::ids::{AdtId, CoroutineId, EnvId, FnId};
use derust_traits::items::{Items, ParamKind, Variance};
use derust_traits::solve::{Asker, Relation, RelationKind};
use derust_traits::term::{Flags, Kind, Mutability, Term};
use rustc_hash::FxHashMap;
use solve::log::{Log, BACKWARD, FORWARD, NONE, UNIVERSAL};
use std::rc::Rc;

/// The placeholders from here on are those that were made here.
const FIRST_ANY: u32 = 1 << 24;

/// A lifetime, by its number in the log.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Region(pub u32);
/// A point of the body.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Point(pub u32);
/// Something that has a value with lifetimes in its type: a variable or the result of an instruction.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct VarId(pub u32);

/// Why one lifetime has to be at least as long as another, what is told first of several coming first. rustc:
/// `ConstraintCategory`, and `constraint_interest` for the order.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Why {
    /// The value is given back.
    Returned,
    /// It becomes an object.
    Unsized,
    /// To a variable, or behind a reference.
    Assigned,
    /// It is an argument of a call.
    Called,
    /// A closure holds it.
    Captured,
    /// A written type.
    Written,
    /// By a bound of what is called or named.
    Demanded,
    /// From one value to the next.
    Moved,
    /// The same value goes to another place.
    Passed,
    /// What is lent is reached through it.
    Reached,
    Other,
}
impl Why {
    /// Between two of the same rank the later one is told.
    fn rank(self) -> u8 {
        match self {
            Why::Returned => 0,
            Why::Unsized => 1,
            Why::Assigned | Why::Called | Why::Captured | Why::Written => 2,
            Why::Demanded => 4,
            Why::Moved | Why::Passed | Why::Reached | Why::Other => 5,
        }
    }
}
/// The relation of a path that a message is about.
pub fn blamed(path: &[Edge]) -> Option<usize> {
    let told = path
        .iter()
        .enumerate()
        .filter(|(_, edge)| edge.at.is_some() || edge.spot.is_some());
    let (n, edge) = told.rev().min_by_key(|(_, edge)| edge.why.rank())?;
    if edge.why != Why::Returned || edge.at.is_none() {
        return Some(n);
    }
    // What gives the value back is said of the expression that makes it.
    let passed = path[..n].iter().rev().take_while(|edge| edge.why == Why::Passed).count();
    let first = n - passed;
    let is_made = first > 0 && path[first - 1].why == Why::Moved && path[first - 1].at.is_some();
    Some(first - usize::from(is_made))
}
/// `longer` lives at least as long as `shorter`, so what is lent for `longer` may be in `shorter`.
#[derive(Clone, Copy, Debug)]
pub struct Edge {
    pub longer: Region,
    pub shorter: Region,
    pub at: Option<Point>,
    pub why: Why,
    /// Of what holds everywhere: where the text says so.
    pub spot: Option<Spot>,
}

/// A type that nobody looks behind has to live at least as long as `shorter`. Which of its bounds says so shows at the
/// end, when it is known how long that is.
#[derive(Clone, Debug)]
pub struct Test {
    /// It lives as long as each of these.
    pub ways: Vec<Region>,
    /// And as long as all of these together.
    pub named: Vec<Region>,
    pub shorter: Region,
    pub at: Option<Point>,
}

/// What a lifetime is that nobody in this body has chosen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outside {
    Static,
    /// A parameter of the item, by its number.
    Named(u32),
    /// Of what a closure has from the function around it: what holds between two of them is for that one to say.
    Around,
    /// One without a name that the caller chooses: any lifetime at all.
    Any,
    /// Of a `for<..>` that has to hold for all.
    Bound,
    /// All in a type of which nothing more is known: a parameter, an associated or opaque type.
    Type(Term),
}

/// See `Regions::ways_from`.
pub struct Ways {
    /// By lifetime, the relation by which it was reached first.
    came: Vec<Option<usize>>,
    /// In the order in which they were reached, the first one first.
    order: Vec<Region>,
}

pub struct Regions<'w, W: Door> {
    pub items: &'w W,
    pub asker: Asker<'w, W>,
    pub env: EnvId,
    pub log: Log,
    pub edges: Vec<Edge>,
    pub tests: Vec<Test>,
    /// The coroutines of this body that have something to drop where they rest.
    pub resting: Vec<CoroutineId>,
    /// Those from outside.
    pub outside: Vec<(Region, Outside)>,
    numbers: FxHashMap<Term, Region>,
    /// Placeholders that were made here, counted from far behind those of the solver.
    placeholders: u32,
    /// What a type implies of its parameters, see `formed`.
    /// The parameters that are constants: these have no lifetimes.
    consts: Vec<u32>,
    pub known_outlives: Vec<Implied>,
    /// How many of these the bounds in scope say: they hold in the closures, too.
    pub known_by_bounds: usize,
    /// The objects whose items are looked at: `trait A: B<Item = Box<dyn A>>` names itself.
    pub objects_around: Vec<Term>,
    pub of_adts: FxHashMap<AdtId, Rc<[Implied]>>,
    /// Only Polonius asks which way loans go in a lifetime, `FORWARD` or `BACKWARD`: by region, as the types of the
    /// variables say.
    pub ways: Option<Vec<u8>>,
}

impl<'w, W: Door> Regions<'w, W> {
    const STATIC: Region = Region(0);

    pub fn new(items: &'w W, asker: Asker<'w, W>) -> Self {
        Regions {
            items,
            asker,
            env: EnvId(0),
            log: Log::default(),
            edges: vec![],
            tests: vec![],
            resting: vec![],
            outside: vec![],
            numbers: FxHashMap::default(),
            placeholders: 0,
            consts: vec![],
            known_outlives: vec![],
            known_by_bounds: 0,
            objects_around: vec![],
            of_adts: FxHashMap::default(),
            ways: None,
        }
    }
    /// Ready for a body with these bounds: no type of an earlier one means anything any more.
    pub fn begin_body(&mut self, env: EnvId, kinds: &[ParamKind]) {
        self.consts.clear();
        self.resting.clear();
        let consts = (0..).zip(kinds).filter(|(_, kind)| **kind == ParamKind::Const);
        self.consts.extend(consts.map(|(n, _)| n));
        self.asker.next_body();
        self.placeholders = 0;
        self.known_outlives.clear();
        self.known_by_bounds = 0;
        self.of_adts.clear();
        self.env = env;
    }
    /// Ready for a function of it.
    pub fn begin(&mut self) {
        // What the types of a closure say is known only in there.
        self.known_outlives.truncate(self.known_by_bounds);
        self.log.clear();
        self.edges.clear();
        self.outside.clear();
        self.tests.clear();
        self.numbers.clear();
        self.ways.iter_mut().for_each(Vec::clear);
        let is_static = self.asker.terms.make(Kind::Static, &[]);
        let region = self.region(is_static);
        debug_assert_eq!(region, Some(Self::STATIC));
    }

    // ---- numbers

    fn new_region(&mut self, outside: Option<Outside>) -> Region {
        let region = Region(self.log.add_region(outside.is_some()));
        self.outside.extend(outside.map(|is| (region, is)));
        region
    }
    /// The number of a lifetime, or of a type of which only a bound can tell how long it lives. `None`: it is bound
    /// within its type, or left out.
    pub fn region(&mut self, term: Term) -> Option<Region> {
        if let Some(known) = self.numbers.get(&term) {
            return Some(*known);
        }
        let outside = match self.asker.terms.kind(term) {
            Kind::LifetimeVar(_) => None,
            Kind::Static => Some(Outside::Static),
            Kind::Named(n) => Some(Outside::Named(n)),
            // One of the solver's own stands for something else in each question.
            Kind::Placeholder(n) if n < FIRST_ANY => return None,
            Kind::Placeholder(_) => Some(Outside::Bound),
            Kind::Param(n) if self.consts.contains(&n) => return None,
            Kind::Param(_) | Kind::Assoc(_) | Kind::Opaque(_) => Some(Outside::Type(term)),
            _ => return None,
        };
        let region = self.new_region(outside);
        self.numbers.insert(term, region);
        Some(region)
    }
    pub fn term_of(&self, region: Region) -> Option<Term> {
        self.numbers.iter().find(|(_, is)| **is == region).map(|(term, _)| *term)
    }
    /// By lifetime: into which ones what is lent for it gets at once.
    pub fn next(&self) -> Vec<Vec<Region>> {
        let mut next_of: Vec<Vec<Region>> = vec![vec![]; self.log.regions.len()];
        for edge in &self.edges {
            next_of[edge.longer.0 as usize].push(edge.shorter)
        }
        next_of
    }
    /// All that what is lent for this lifetime may get into. `next_of`: see `next`.
    pub fn reached(next_of: &[Vec<Region>], from: Region) -> Vec<Region> {
        let mut seen = vec![false; next_of.len()];
        seen[from.0 as usize] = true;
        let mut found = vec![from];
        let mut next = 0;
        while let Some(at) = found.get(next).copied() {
            next += 1;
            for to in &next_of[at.0 as usize] {
                if !std::mem::replace(&mut seen[to.0 as usize], true) {
                    found.push(*to)
                }
            }
        }
        found.remove(0);
        found
    }
    /// The lifetimes in a term, each as often as it is there.
    pub fn regions_in(&mut self, term: Term) -> Vec<Region> {
        self.lifetimes_in(term)
            .into_iter()
            .filter_map(|term| self.region(term))
            .collect()
    }
    pub fn lifetimes_in(&self, term: Term) -> Vec<Term> {
        let mut found = vec![];
        let terms = &self.asker.terms;
        terms.visit_each(term, &mut |part| {
            if terms.kind(part).is_lifetime() {
                found.push(part)
            }
            terms.has(part, Flags::LIFETIME.or(Flags::PLACEHOLDER))
        });
        found
    }
    /// Does the type have a lifetime of its own?
    pub fn has_lifetimes(&self, term: Term) -> bool {
        self.asker.terms.has(term, Flags::LIFETIME.or(Flags::PLACEHOLDER))
    }

    /// A variable for something with this type, whose lifetimes are new. `at`: where it comes into being, if it is only
    /// there from then on.
    pub fn new_var(&mut self, ty: Term, at: Option<Point>) -> VarId {
        let var = VarId(self.log.add_var(at.map_or(0, |at| at.0)));
        self.has_type(var, ty);
        var
    }
    /// Loans go on with what may become shorter, and back where it may become longer. rustc: `live_region_variances`.
    fn note_ways(&mut self, ty: Term, at: Variance) {
        let kind = self.asker.terms.kind(ty);
        if !self.has_lifetimes(ty) {
            return;
        }
        if let (true, Some(region)) = (kind.is_lifetime(), self.region(ty)) {
            let way = match at {
                Variance::Bivariant => 0,
                Variance::Covariant => FORWARD,
                Variance::Contravariant => BACKWARD,
                Variance::Invariant => FORWARD | BACKWARD,
            };
            let ways = self.ways.as_mut().expect("Polonius asks");
            ways.resize(ways.len().max(region.0 as usize + 1), 0);
            ways[region.0 as usize] |= way;
            return;
        }
        let of_adt = match kind {
            Kind::Adt(id) => Items::variances(self.items, id).to_vec(),
            _ => vec![],
        };
        let children = self.asker.terms.children(ty).to_vec();
        for (i, child) in children.iter().enumerate() {
            let inner = Variance::of_child(kind, i, children.len(), &of_adt);
            self.note_ways(*child, at.within(inner))
        }
    }
    /// Tells the log. One that no variable has goes both ways.
    pub fn tell_ways(&mut self) {
        for (region, way) in self.log.regions.iter_mut().zip(self.ways.iter().flatten()) {
            if *way != 0 && region.flags & u32::from(UNIVERSAL) == 0 {
                region.flags = region.flags & !u32::from(FORWARD | BACKWARD) | u32::from(*way)
            }
        }
    }
    /// The variable is of this type, and keeps alive what lifetimes its values need.
    pub fn has_type(&mut self, var: VarId, ty: Term) {
        if self.ways.is_some() {
            self.note_ways(ty, Variance::Covariant)
        }
        for part in self.alive_in(ty) {
            for region in self.regions_in(part) {
                self.belongs(region, var)
            }
        }
        if self.asker.terms.has(ty, Flags::ASSOC.or(Flags::OPAQUE)) {
            for region in self.regions_in(ty) {
                self.log.is_unasked(region.0)
            }
        }
    }
    /// The lifetime is alive while the variable is.
    pub fn belongs(&mut self, region: Region, var: VarId) {
        self.log.belongs(region.0, var.0)
    }

    /// The lifetime comes from outside: `is` says what is known of it. It must be new here.
    pub fn is_outside(&mut self, term: Term, is: Outside) {
        if !self.numbers.contains_key(&term) && self.asker.terms.kind(term).is_lifetime() {
            let region = self.new_region(Some(is));
            self.numbers.insert(term, region);
        }
    }
    /// It is part of a type that whoever called sees, but was chosen here. Loans only go on in it, see
    /// `Log::add_region`.
    pub fn stays_alive(&mut self, region: Region) {
        self.log.make_universal(region.0)
    }
    pub fn lives_everywhere(&self, region: Region) -> bool {
        self.log.is_universal(region.0)
    }
    /// The shortest way from one lifetime to one that `is_it`, relation by relation. rustc: `find_constraint_paths`.
    pub fn path(&self, from: Region, is_it: impl Fn(Region) -> bool) -> Option<Vec<Edge>> {
        self.path_in(&self.ways_from(from, &is_it), is_it)
    }
    /// The shortest ways to all lifetimes that are reached, up to the first one that `is_last`.
    pub fn ways_from(&self, from: Region, is_last: impl Fn(Region) -> bool) -> Ways {
        let mut came: Vec<Option<usize>> = vec![None; self.log.regions.len()];
        let mut order = vec![from];
        let mut out = vec![];
        let mut next = 0;
        while let Some(region) = order.get(next).copied() {
            next += 1;
            if region != from && is_last(region) {
                break;
            }
            // The log has the relations out of each lifetime, the last one first, with the numbers that they have here.
            out.clear();
            let first = self.log.regions[region.0 as usize].rel;
            let next = |n: &u32| Some(self.log.rels[*n as usize].next).filter(|n| *n != NONE);
            out.extend(std::iter::successors(Some(first).filter(|n| *n != NONE), next));
            for n in out.iter().rev().map(|n| *n as usize) {
                let edge = &self.edges[n];
                let before = &mut came[edge.shorter.0 as usize];
                if before.is_none() && edge.shorter != from {
                    *before = Some(n);
                    order.push(edge.shorter)
                }
            }
        }
        Ways { came, order }
    }
    pub fn path_in(&self, Ways { came, order }: &Ways, is_it: impl Fn(Region) -> bool) -> Option<Vec<Edge>> {
        let from = order[0];
        let mut at = order[1..].iter().copied().find(|region| is_it(*region))?;
        let mut path = vec![];
        while at != from {
            let edge = self.edges[came[at.0 as usize].expect("it was reached")];
            path.push(edge);
            at = edge.longer
        }
        path.reverse();
        Some(path)
    }

    // ---- types

    /// The type of the body with a new lifetime wherever one is.
    pub fn renew(&mut self, erased: Term) -> Term {
        let erased = if self.asker.terms.has(erased, Flags::OPAQUE) {
            self.with_captures(erased)
        } else {
            erased
        };
        if !self.has_lifetimes(erased) {
            return erased;
        }
        self.asker.with_new_lifetimes(erased)
    }
    /// A written type with new lifetimes for those that have a number only within it: see `LEFT_OUT`.
    pub fn with_numbered(&mut self, written: Term) -> Term {
        if !self.asker.terms.has(written, Flags::PLACEHOLDER) {
            return written;
        }
        let mut numbered = vec![];
        for part in self.lifetimes_in(written) {
            if let Kind::Placeholder(LEFT_OUT..) = self.asker.terms.kind(part)
                && !numbered.iter().any(|(old, _)| *old == part)
            {
                numbered.push((part, self.new_lifetime()))
            }
        }
        self.asker
            .terms
            .map(written, &mut |terms, t, _| match numbered.iter().find(|(old, _)| *old == t) {
                Some((_, new)) => Some(*new),
                None => (!terms.has(t, Flags::PLACEHOLDER)).then_some(t),
            })
    }
    /// The opaque types in it with a place for each lifetime that they capture.
    fn with_captures(&mut self, ty: Term) -> Term {
        let children = self.asker.terms.children(ty).to_vec();
        let mut new: Vec<Term> = children.iter().map(|child| self.with_captures(*child)).collect();
        let kind = self.asker.terms.kind(ty);
        if let Kind::Opaque(id) = kind {
            let (own, captured) = self.items.captured_by(id);
            let missing = (own + captured).saturating_sub(children.len());
            if missing == captured {
                // A lifetime among its own arguments means nothing.
                let for_ever = self.asker.terms.make(Kind::Static, &[]);
                for own in new.iter_mut().filter(|own| self.asker.terms.kind(**own) == Kind::Erased) {
                    *own = for_ever
                }
                let erased = self.asker.terms.global.erased();
                new.extend(std::iter::repeat_n(erased, captured))
            }
        }
        if new == children {
            ty
        } else {
            self.asker.terms.make(kind, &new)
        }
    }
    /// The type with its associated types replaced by what they stand for.
    pub fn normal(&mut self, ty: Term, at: Option<Point>, why: Why) -> Term {
        if !self.asker.terms.has(ty, Flags::ASSOC) {
            return ty;
        }
        let (ty, relations) = self.asker.normal_with_lifetimes(ty, self.env);
        self.note(&relations, at, why);
        ty
    }
    /// The same with the lifetimes that the type has already, where those that come new are equal to them. So a type
    /// within itself is the same one again: `struct A<'a>(Cow<'a, [A<'a>]>)`.
    pub fn normal_in_its_own(&mut self, ty: Term) -> Term {
        if !self.asker.terms.has(ty, Flags::ASSOC) {
            return ty;
        }
        let (value, relations) = self.asker.normal_with_lifetimes(ty, self.env);
        self.note(&relations, None, Why::Other);
        let own = self.lifetimes_in(ty);
        let outlives = |a: Term, b: Term| {
            relations.iter().any(|relation| {
                let is_equal = matches!(relation.kind, RelationKind::Equal | RelationKind::EqualBelow);
                relation.sides == [a, b] || is_equal && relation.sides == [b, a]
            })
        };
        let mut known: Vec<(Term, Option<Term>)> = vec![];
        for new in self.lifetimes_in(value) {
            if !own.contains(&new) && !known.iter().any(|(of, _)| *of == new) {
                known.push((new, own.iter().copied().find(|own| outlives(new, *own) && outlives(*own, new))))
            }
        }
        if known.iter().all(|(_, is)| is.is_none()) {
            return value;
        }
        self.asker
            .terms
            .map(value, &mut |_, part, _| known.iter().find(|(of, _)| *of == part).and_then(|(_, is)| *is))
    }
    /// The goal holds, by types: what does it demand of lifetimes?
    pub fn demand(&mut self, goal: Term, at: Option<Point>, why: Why) {
        let terms = &self.asker.terms;
        if let Kind::TypeOutlives | Kind::Outlives = terms.kind(goal) {
            let (longer, shorter) = (terms.child(goal, 0), terms.child(goal, 1));
            let longer = self.normal(longer, at, why);
            return self.outlives(longer, shorter, at, why);
        }
        // `F: FnMut(I::Item) -> B`: what the item is.
        let goal = match self.asker.terms.kind(goal) {
            Kind::Trait(_) if self.asker.terms.has(goal, Flags::ASSOC) => self.normal(goal, at, why),
            _ => goal,
        };
        if self.has_lifetimes(goal) {
            let relations = self.asker.relations_of(goal, self.env);
            self.note(&relations, at, why)
        }
    }
    pub fn is_copy(&mut self, ty: Term, at: Point) {
        let copy = Door::lang(self.items).copy;
        let goal = self.asker.terms.make(Kind::Trait(copy), &[ty]);
        self.demand(goal, Some(at), Why::Demanded)
    }
    /// All in the type lives at least as long.
    pub fn outlives(&mut self, ty: Term, shorter: Term, at: Option<Point>, why: Why) {
        if let Some(shorter) = self.region(shorter) {
            self.all_outlive(ty, shorter, at, why)
        }
    }
    fn all_outlive(&mut self, ty: Term, shorter: Region, at: Option<Point>, why: Why) {
        for part in self.asker.parts_that_outlive(ty) {
            if !matches!(self.asker.terms.kind(part), Kind::Assoc(_) | Kind::Opaque(_)) {
                if let Some(longer) = self.region(part) {
                    self.edge(longer, shorter, at, why)
                }
                continue;
            }
            // By what it is declared to be, by a bound in scope, or by all that it names. rustc: `alias_must_outlive`.
            let (declared, known) = (self.declared_to_last(part), self.known_to_last(part));
            let is_static = |least: &Term| self.asker.terms.kind(*least) == Kind::Static;
            if declared.iter().chain(&known).any(is_static) {
                continue;
            }
            let only = declared
                .first()
                .copied()
                .filter(|only| declared.iter().chain(&known).all(|other| other == only));
            if let Some(least) = only.and_then(|only| self.region(only)) {
                self.edge(least, shorter, at, why);
                continue;
            }
            let ways: Vec<Region> = declared
                .into_iter()
                .chain(known)
                .filter_map(|least| self.region(least))
                .collect();
            if !ways.is_empty() {
                let named = self.asker.terms.children(part).to_vec();
                let named = named
                    .into_iter()
                    .flat_map(|child| self.asker.parts_that_outlive(child))
                    .collect::<Vec<_>>();
                let named = named.into_iter().filter_map(|part| self.region(part)).collect();
                self.tests.push(Test { ways, named, shorter, at });
                continue;
            }
            for child in self.asker.terms.children(part).to_vec() {
                self.all_outlive(child, shorter, at, why)
            }
        }
    }
    fn note(&mut self, relations: &[Relation], at: Option<Point>, why: Why) {
        for Relation { kind, sides: [a, b] } in relations {
            if matches!(self.asker.terms.kind(*a), Kind::Assoc(_) | Kind::Opaque(_)) {
                self.outlives(*a, *b, at, why);
                continue;
            }
            let (Some(a), Some(b)) = (self.region(*a), self.region(*b)) else {
                continue;
            };
            self.edge(a, b, at, why);
            if matches!(kind, RelationKind::Equal | RelationKind::EqualBelow) {
                self.edge(b, a, at, why)
            }
        }
    }
    pub fn edge(&mut self, longer: Region, shorter: Region, at: Option<Point>, why: Why) {
        if longer == shorter {
            return;
        }
        self.edges.push(Edge { longer, shorter, at, why, spot: None });
        match at {
            Some(at) => self.log.relate(longer.0, shorter.0, at.0),
            None => self.log.relate_always(longer.0, shorter.0),
        }
    }

    /// What a closure needs, wherever it is made. `spot`: what in it does.
    pub fn needs(&mut self, longer: Region, shorter: Region, why: Why, spot: Spot) {
        let before = self.edges.len();
        self.edge(longer, shorter, None, why);
        self.edges[before..].iter_mut().for_each(|edge| edge.spot = Some(spot))
    }
    /// A value of type `sub` goes where `sup` is wanted.
    pub fn flows(&mut self, sub: Term, sup: Term, at: Option<Point>, why: Why) {
        let terms = &self.asker.terms;
        // `&mut (dyn A + 'long)` becomes `&mut (dyn A + 'short)`, though what a `&mut` leads to may not vary: as a
        // change of type, which nobody writes as there is nothing to do.
        if let (Kind::Ref(_), Kind::Ref(_)) = (terms.kind(sub), terms.kind(sup)) {
            let [(short, from), (wanted, to)] = [sub, sup].map(|of| (terms.child(of, 0), terms.child(of, 1)));
            if terms.kind(from) == Kind::Dyn && terms.kind(to) == Kind::Dyn {
                self.relate(short, wanted, Variance::Covariant, at, why);
                return self.relate(from, to, Variance::Covariant, at, why);
            }
        }
        // A `&mut` that is taken for a `&`.
        if let (Kind::Ref(Mutability::Mut), Kind::Ref(Mutability::Not)) = (terms.kind(sub), terms.kind(sup)) {
            let [(long, from), (short, to)] = [sub, sup].map(|of| (terms.child(of, 0), terms.child(of, 1)));
            self.relate(long, short, Variance::Covariant, at, why);
            return self.relate(from, to, Variance::Covariant, at, why);
        }
        // The same within a `Pin`.
        if let (Kind::Adt(id), Kind::Adt(other)) = (terms.kind(sub), terms.kind(sup))
            && id == other
            && id == Door::lang(self.items).pin
        {
            return self.flows(terms.child(sub, 0), terms.child(sup, 0), at, why);
        }
        self.relate(sub, sup, Variance::Covariant, at, why)
    }
    pub fn relate(&mut self, a: Term, b: Term, variance: Variance, at: Option<Point>, why: Why) {
        if a == b || variance == Variance::Bivariant {
            return;
        }
        let terms = &self.asker.terms;
        let (kind_a, kind_b) = (terms.kind(a), terms.kind(b));
        if kind_a.is_lifetime() && kind_b.is_lifetime() {
            let (Some(a), Some(b)) = (self.region(a), self.region(b)) else {
                return;
            };
            if variance != Variance::Contravariant {
                self.edge(a, b, at, why)
            }
            if variance != Variance::Covariant {
                self.edge(b, a, at, why)
            }
            return;
        }
        if !self.has_lifetimes(a) && !self.has_lifetimes(b) && !binds(kind_a) && !binds(kind_b) {
            return;
        }
        if binds(kind_a) && binds(kind_b) && lifetimes_of(kind_a) + lifetimes_of(kind_b) > 0 {
            if variance != Variance::Contravariant {
                self.relate_opened(a, b, Variance::Covariant, at, why)
            }
            if variance != Variance::Covariant {
                self.relate_opened(b, a, Variance::Covariant, at, why)
            }
            return;
        }
        let (of_a, of_b) = (terms.children(a).to_vec(), terms.children(b).to_vec());
        // A part of an array has a length that nobody noted.
        if let (Kind::Array | Kind::Slice, Kind::Array | Kind::Slice) = (kind_a, kind_b) {
            return self.relate(of_a[0], of_b[0], variance, at, why);
        }
        // They fit but for their lifetimes, or one of them is a type that nobody looks behind.
        let are_like = kind_a == kind_b || matches!((kind_a, kind_b), (Kind::FnPointer(..), Kind::FnPointer(..)));
        if !are_like || of_a.len() != of_b.len() {
            return;
        }
        let of_adt = match kind_a {
            Kind::Adt(id) => Items::variances(self.items, id).to_vec(),
            Kind::Function(id) => self.variances_of_fn(id, of_a.len()),
            _ => vec![],
        };
        let lasts = kind_a == Kind::Dyn && self.is_static_object(a);
        for (i, (a, b)) in of_a.iter().zip(&of_b).enumerate() {
            // An object of a trait that demands `'static` lives as long as anybody says.
            if lasts && self.asker.terms.kind(*a).is_lifetime() {
                continue;
            }
            let inner = match kind_a {
                // Its parts say themselves what may vary.
                Kind::Dyn => Variance::Covariant,
                Kind::Function(_) => of_adt.get(i).copied().unwrap_or(Variance::Invariant),
                _ => Variance::of_child(kind_a, i, of_a.len(), &of_adt),
            };
            self.relate(*a, *b, variance.within(inner), at, why)
        }
    }
    /// How the type of a fn's name depends on its arguments: as its signature does. One that is not in there may not
    /// vary. rustc: `variances_of`. None if the name does not have all `count` arguments.
    fn variances_of_fn(&self, id: FnId, count: usize) -> Vec<Variance> {
        let Some(said) = self.items.said(id).filter(|said| said.kinds.len() == count) else {
            return vec![];
        };
        let mut found = vec![Variance::Bivariant; count];
        self.note_uses(said.pointer, Variance::Covariant, &mut found);
        for (one, kind) in found.iter_mut().zip(said.kinds) {
            if *one == Variance::Bivariant || *kind == ParamKind::Const {
                *one = Variance::Invariant
            }
        }
        found
    }
    fn note_uses(&self, term: Term, at: Variance, found: &mut [Variance]) {
        let (kind, children) = self.asker.terms.kind_and_children(term);
        if let Kind::Param(n) | Kind::Named(n) = kind {
            if let Some(one) = found.get_mut(n as usize) {
                *one = one.and(at)
            }
            return;
        }
        let of_adt = match kind {
            Kind::Adt(id) => Items::variances(self.items, id),
            _ => &[],
        };
        for (i, child) in children.iter().enumerate() {
            let inner = Variance::of_child(kind, i, children.len(), of_adt);
            self.note_uses(*child, at.within(inner), found)
        }
    }
    fn is_static_object(&self, ty: Term) -> bool {
        let terms = &self.asker.terms;
        terms.children(ty).iter().any(|part| match terms.kind(*part) {
            Kind::DynTrait(id, _) => self.is_for_ever(id, 0),
            _ => false,
        })
    }
    /// What binds lifetimes: the subtype must do for any that the other one names.
    fn relate_opened(&mut self, sub: Term, sup: Term, variance: Variance, at: Option<Point>, why: Why) {
        let any = self.some_of_binder(sup, true);
        let some = self.some_of_binder(sub, false);
        let (kind, sup, sub) = (self.asker.terms.kind(sub), self.opened(sup, &any), self.opened(sub, &some));
        if sup.len() != sub.len() {
            return;
        }
        for i in 0..sub.len() {
            let inner = Variance::of_child(kind, i, sub.len(), &[]);
            self.relate(sub[i], sup[i], variance.within(inner), at, why)
        }
    }
    /// Lifetimes for what this type binds: new ones, or any.
    fn some_of_binder(&mut self, ty: Term, any: bool) -> Vec<Term> {
        let count = lifetimes_of(self.asker.terms.kind(ty));
        (0..count)
            .map(|_| if any { self.any_lifetime() } else { self.new_lifetime() })
            .collect()
    }
    pub fn new_lifetime(&mut self) -> Term {
        self.asker.lifetime_variable()
    }
    fn any_lifetime(&mut self) -> Term {
        self.placeholders += 1;
        self.asker.terms.make(Kind::Placeholder(FIRST_ANY + self.placeholders), &[])
    }
    /// The parts of what binds lifetimes, with these in their place.
    pub fn opened(&mut self, ty: Term, with: &[Term]) -> Vec<Term> {
        let parts = self.asker.terms.children(ty).to_vec();
        if with.is_empty() {
            return parts;
        }
        parts.into_iter().map(|part| self.asker.terms.open(part, with)).collect()
    }
    /// The signature of a closure as its body sees it: what it takes, and last what it gives back.
    pub fn for_caller(&mut self, pointer: Term) -> Vec<Term> {
        let count = self.some_of_binder(pointer, false).len();
        let any: Vec<Term> = (0..count).map(|_| self.of_caller()).collect();
        self.opened(pointer, &any)
    }
    /// A lifetime without a name that the caller chooses.
    pub fn of_caller(&mut self) -> Term {
        let any = self.any_lifetime();
        self.is_outside(any, Outside::Any);
        any
    }
    /// The signature of a function pointer for one call: what it takes, and last what it gives back.
    pub fn called(&mut self, pointer: Term) -> Vec<Term> {
        let some = self.some_of_binder(pointer, false);
        self.opened(pointer, &some)
    }
}

/// How many it binds.
fn lifetimes_of(kind: Kind) -> u16 {
    match kind {
        Kind::FnPointer(_, n) | Kind::DynTrait(_, n) | Kind::DynAssoc(_, n) | Kind::UnsafeBinder(n) => n,
        _ => 0,
    }
}
fn binds(kind: Kind) -> bool {
    matches!(kind, Kind::FnPointer(..) | Kind::DynTrait(..) | Kind::DynAssoc(..) | Kind::UnsafeBinder(_))
}
