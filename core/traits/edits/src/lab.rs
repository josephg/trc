//! A world made of a template by recipes, with tables that give up what nobody needs. Its items have numbers of their
//! own, which mean something new once they are free.
use crate::template::*;
use derust_traits::{
    env::Envs,
    heads::{Bucket, Head},
    ids::*,
    items::*,
    known::{Known, Mode, Rules},
    reads::{Read, ReadKind},
    solve::Asker,
    tables::{Held, Tables},
    term::*,
    terms::Terms,
};
use derust_traits_world::variance::both;
use rustc_hash::{FxHashMap, FxHashSet};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

/// Numbers for the items, or the impls, of the template.
#[derive(Default)]
pub struct Numbers {
    /// By the number in the template. `None`: it is gone, or has never been there.
    of: Vec<Option<u32>>,
    /// By the number here.
    back: Vec<Option<u32>>,
    free: Vec<u32>,
    /// Numbers of what is gone, until no old result is left.
    waiting: Vec<u32>,
}
impl Numbers {
    pub fn get(&self, of: u32) -> Option<u32> {
        *self.of.get(of as usize)?
    }
    /// The number in the template, and nothing that is one if it is gone.
    pub fn back(&self, number: u32) -> u32 {
        self.back[number as usize].unwrap_or(u32::MAX)
    }
    fn enter(&mut self, of: u32) -> u32 {
        if let Some(there) = self.get(of) {
            return there;
        }
        let number = self.free.pop().unwrap_or_else(|| {
            self.back.push(None);
            self.back.len() as u32 - 1
        });
        if self.of.len() <= of as usize {
            self.of.resize(of as usize + 1, None);
        }
        self.of[of as usize] = Some(number);
        self.back[number as usize] = Some(of);
        number
    }
    fn leave(&mut self, of: u32) {
        if let Some(number) = self.of.get_mut(of as usize).and_then(Option::take) {
            self.waiting.push(number);
        }
    }
    /// No old result is left: from now on the numbers of what is gone can mean something else.
    pub fn reuse(&mut self) {
        for number in self.waiting.drain(..) {
            self.back[number as usize] = None;
            self.free.push(number);
        }
    }
}

pub struct Lab {
    pub template: Arc<Template>,
    pub recipes: Recipes,
    pub items: Numbers,
    pub impls: Numbers,
    pub tables: Tables,
    lang: Lang,
    /// What is in force, by the places of the template, and which place it has by the numbers here.
    rows: FxHashMap<Place, (Place, Arc<Row>)>,
    /// The same by the numbers here.
    by_number: FxHashMap<Place, Arc<Row>>,
    /// As a row says it, before how types depend on their arguments is worked out.
    buckets: FxHashMap<(TraitId, Option<Head>), Bucket>,
    no_impls: Bucket,
    /// How many impls of a trait specialise another.
    special: FxHashMap<TraitId, u32>,
    envs: FxHashMap<u32, EnvId>,
    /// Opaque types of the template of which only a body knows what is behind them. Their rows don't say it.
    pub late: FxHashSet<u32>,
    /// Whether `put_in_force` compares ways to find the answers that may change.
    pub is_studied: bool,
    /// Lists of impls keep the order of the template.
    pub is_in_order: bool,
}

/// What came of putting rows in force.
#[derive(Default, Debug)]
pub struct Effects {
    /// What readers outside of the solver have to hear of.
    pub changed: Vec<Read>,
    /// The bounds in scope within these items are others.
    pub bounds: Vec<u32>,
    /// How many answers were emptied.
    pub emptied: usize,
    pub study: Option<Study>,
    /// How long it took to take marks back, if any had to be: that looks at all terms.
    pub for_marks: Option<Duration>,
    /// How long the solver's tables took to hear of the change.
    pub telling: Duration,
}
/// Which answers an edit would empty by coarser and by simpler ways than the one that is used.
#[derive(Default, Debug)]
pub struct Study {
    /// If goals were not compared with the header of an impl.
    pub by_lists: FxHashSet<(usize, AnswerId)>,
    /// If only what a goal says itself counted, and nothing that was noted.
    pub by_goals: FxHashSet<(usize, AnswerId)>,
}

/// Brings a term of the template into a world. `None`: it is about something that is gone.
pub struct Translator<'a> {
    pub lab: &'a Lab,
    done: FxHashMap<Term, Option<Term>>,
}
impl<'a> Translator<'a> {
    pub fn new(lab: &'a Lab) -> Self {
        Translator { lab, done: FxHashMap::default() }
    }
    pub fn term(&mut self, term: Term) -> Option<Term> {
        if let Some(&done) = self.done.get(&term) {
            return done;
        }
        let new = self.term_in(term);
        self.done.insert(term, new);
        new
    }
    fn term_in(&mut self, term: Term) -> Option<Term> {
        let from = self.lab.template.world.terms();
        let to = &self.lab.tables.terms;
        let mut kind = from.kind(term);
        if let Some(item) = item_of(kind) {
            kind = with_item(kind, self.lab.items.get(item)?);
        }
        kind = match kind {
            Kind::Value(text) => Kind::Value(to.text(&from.text_of(text))),
            Kind::Pattern(text) => Kind::Pattern(to.text(&from.text_of(text))),
            Kind::FnPointer(header, n) => {
                Kind::FnPointer(FnHeader { abi: to.text(&from.text_of(header.abi)), ..header }, n)
            }
            kind => kind,
        };
        let children: Option<Vec<Term>> = from.children(term).iter().map(|&t| self.term(t)).collect();
        Some(to.make(kind, &children?))
    }
    fn scheme(&mut self, scheme: Scheme) -> Option<Scheme> {
        Some(Scheme { erased: self.term(scheme.erased)?, written: self.term(scheme.written)? })
    }
    /// Bounds about something that is gone are left out.
    fn schemes(&mut self, all: &[Scheme]) -> Vec<Scheme> {
        all.iter().filter_map(|&s| self.scheme(s)).collect()
    }
    /// A field or the like is an error then, as in rustc.
    pub fn part(&mut self, scheme: Scheme) -> Scheme {
        self.scheme(scheme).unwrap_or_else(|| {
            let error = self.lab.tables.terms.make(Kind::Error, &[]);
            Scheme { erased: error, written: error }
        })
    }
    fn parts(&mut self, all: &[Scheme]) -> Vec<Scheme> {
        let mut found: Vec<Scheme> = vec![];
        for &scheme in all {
            let part = self.part(scheme);
            if !found.contains(&part) {
                found.push(part);
            }
        }
        found
    }

    /// The row of the template by the recipe that is in force, in the terms of this world.
    pub fn row(&mut self, place: Place) -> Option<Row> {
        let lab = self.lab;
        let recipe = lab.recipes.get(&place).copied().unwrap_or_default();
        let item = |id: u32| lab.items.get(id);
        let is_late = place.item().is_some_and(|item| lab.late.contains(&item));
        Some(match lab.template.row(place, recipe)? {
            Row::Trait(x) => Row::Trait(Trait {
                supers: self.schemes(&x.supers),
                clauses: self.schemes(&x.clauses),
                items: x.items.iter().filter_map(|id| item(id.0)).map(AssocId).collect(),
                ..x
            }),
            Row::Assoc(x) => Row::Assoc(Assoc {
                of: TraitId(item(x.of.0)?),
                bounds: self.schemes(&x.bounds),
                inner_bounds: self.schemes(&x.inner_bounds),
                clauses: self.schemes(&x.clauses),
                ..x
            }),
            Row::Adt(x) => Row::Adt(Adt {
                sized: x.sized.map(|s| self.part(s)),
                meta_sized: x.meta_sized.map(|s| self.part(s)),
                discriminant: x.discriminant.and_then(|t| self.term(t)),
                last: x.last.map(|s| self.part(s)),
                fields: self.parts(&x.fields),
                clauses: self.schemes(&x.clauses),
                // Worked out when the row is put in force.
                variances: Box::default(),
                ..x
            }),
            Row::Opaque(x) => Row::Opaque(Opaque {
                hidden: x.hidden.filter(|_| !is_late).map(|s| self.part(s)),
                bounds: self.schemes(&x.bounds),
                inner_bounds: self.schemes(&x.inner_bounds),
                clauses: self.schemes(&x.clauses),
            }),
            Row::Function(x) => {
                Row::Function(FnItem { signature: self.scheme(x.signature)?, clauses: self.schemes(&x.clauses), ..x })
            }
            Row::Coroutine(x) => Row::Coroutine(Coroutine { hidden: self.parts(&x.hidden), ..x }),
            Row::Impl(x) => Row::Impl(Impl {
                of: TraitId(item(x.of.0)?),
                head: self.scheme(x.head)?,
                clauses: self.schemes(&x.clauses),
                wider: x.wider.iter().filter_map(|id| lab.impls.get(id.0)).map(ImplId).collect(),
                values: x
                    .values
                    .iter()
                    .filter_map(|(id, value)| {
                        let AssocValue { value, is_final, is_own } = *value;
                        let value = value.map(|s| self.part(s));
                        Some((AssocId(item(id.0)?), AssocValue { value, is_final, is_own }))
                    })
                    .collect(),
                ..x
            }),
            Row::Bounds(x) => Row::Bounds(self.schemes(&x)),
        })
    }
}

impl Lab {
    /// A world without rows. `is_shuffled`: items get numbers in another order than in the template.
    pub fn new(template: &Arc<Template>, recipes: Recipes, is_shuffled: bool) -> Lab {
        let mut items = Numbers::default();
        let mut all: Vec<u32> = (0..template.world.item_count() as u32).collect();
        if is_shuffled {
            all.reverse();
        }
        let is_gone = |item: u32| {
            let places = [Place::Trait(item), Place::Adt(item), Place::Opaque(item), Place::Function(item)];
            places.iter().any(|place| recipes.get(place).is_some_and(|r| r.is_gone))
        };
        let of_gone_trait =
            |item: u32| matches!(template.rows.get(&Place::Assoc(item)), Some(Row::Assoc(x)) if is_gone(x.of.0));
        for item in all {
            if !is_gone(item) && !of_gone_trait(item) {
                items.enter(item);
            }
        }
        let mut lab = Lab {
            template: template.clone(),
            recipes,
            items,
            impls: Numbers::default(),
            tables: Tables::new(None),
            lang: Lang::default(),
            rows: FxHashMap::default(),
            by_number: FxHashMap::default(),
            buckets: FxHashMap::default(),
            no_impls: Bucket::default(),
            special: FxHashMap::default(),
            envs: FxHashMap::default(),
            late: FxHashSet::default(),
            is_studied: false,
            is_in_order: std::env::var_os("IN_ORDER").is_some(),
        };
        let lang = template.world.lang();
        lab.lang = Lang {
            sized: lang.sized.and_then(|id| lab.items.get(id.0)).map(TraitId),
            copy: lang.copy.and_then(|id| lab.items.get(id.0)).map(TraitId),
            future: lang.future.and_then(|id| lab.items.get(id.0)).map(TraitId),
            dyn_metadata: lang.dyn_metadata.and_then(|id| lab.items.get(id.0)).map(AdtId),
        };
        lab.tables = Tables::new(lab.lang.sized);
        for &place in template.rows.keys() {
            if let Place::Impl(i) = place {
                lab.impls.enter(i);
            }
        }
        lab
    }
    /// The number here of the row at a place, as a place.
    fn numbered(&self, place: Place) -> Option<Place> {
        Some(match place {
            Place::Trait(i) => Place::Trait(self.items.get(i)?),
            Place::Assoc(i) => Place::Assoc(self.items.get(i)?),
            Place::Adt(i) => Place::Adt(self.items.get(i)?),
            Place::Opaque(i) => Place::Opaque(self.items.get(i)?),
            Place::Function(i) => Place::Function(self.items.get(i)?),
            Place::Coroutine(i) => Place::Coroutine(self.items.get(i)?),
            Place::Impl(i) => Place::Impl(self.impls.get(i)?),
            Place::Bounds(_) => place,
        })
    }
    pub fn row_at(&self, place: Place) -> Option<&Arc<Row>> {
        self.rows.get(&place).map(|(_, row)| row)
    }

    /// Takes in other recipes: which rows have to be made again. Items that come get a number, those that go lose it.
    /// And the items for which that is so.
    pub fn change_recipes(&mut self, changes: &[(Place, Recipe)]) -> (Vec<Place>, Vec<u32>) {
        let mut moved = vec![];
        let mut dirty: FxHashSet<Place> = FxHashSet::default();
        let template = self.template.clone();
        for &(place, recipe) in changes {
            let was_gone = self.recipes.get(&place).is_some_and(|r| r.is_gone);
            if recipe == Recipe::default() {
                self.recipes.remove(&place);
            } else {
                self.recipes.insert(place, recipe);
            }
            dirty.insert(place);
            if was_gone == recipe.is_gone {
                continue;
            }
            if let Place::Impl(i) = place {
                // Those that specialise it name it.
                let narrower = template.rows.iter().filter_map(|(&other, row)| match row {
                    Row::Impl(x) if x.wider.contains(&ImplId(i)) => Some(other),
                    _ => None,
                });
                dirty.extend(narrower);
                continue;
            }
            let Some(item) = place.item() else { continue };
            // With a trait its associated types come and go.
            let mut items = vec![item];
            if let Some(Row::Trait(x)) = template.rows.get(&place) {
                items.extend(x.items.iter().map(|id| id.0));
            }
            for item in items {
                if recipe.is_gone {
                    self.items.leave(item);
                } else {
                    self.items.enter(item);
                }
                moved.push(item);
                dirty.extend(template.naming.get(&item).into_iter().flatten());
                dirty.extend(
                    [Place::Assoc(item)]
                        .into_iter()
                        .filter(|place| template.rows.contains_key(place)),
                );
            }
        }
        // A row that takes parts of another one is made again with it.
        let like = self
            .recipes
            .iter()
            .filter(|(_, r)| r.like.is_some_and(|other| dirty.contains(&other)));
        let like: Vec<Place> = like.map(|(&place, _)| place).collect();
        dirty.extend(like);
        // An impl has its number as long as it has a row; one that comes again gets one before others name it.
        for &(place, recipe) in changes {
            if let Place::Impl(i) = place {
                if recipe.is_gone {
                    self.impls.leave(i);
                } else {
                    self.impls.enter(i);
                }
            }
        }
        let mut dirty: Vec<Place> = dirty.into_iter().collect();
        dirty.sort();
        (dirty, moved)
    }

    /// How types depend on their arguments, for these and all that name them; and which came out differently.
    fn work_out_variances(&mut self, changed: &[Place]) -> Vec<u32> {
        let mut todo: Vec<u32> = changed
            .iter()
            .filter_map(|place| if let Place::Adt(i) = place { Some(*i) } else { None })
            .collect();
        let mut all: Vec<u32> = vec![];
        let mut seen: FxHashSet<u32> = todo.iter().copied().collect();
        while let Some(i) = todo.pop() {
            all.push(i);
            for place in self.template.naming.get(&i).into_iter().flatten() {
                if let Place::Adt(other) = *place {
                    if seen.insert(other) {
                        todo.push(other);
                    }
                }
            }
            // Those that have the fields of another type.
            let like = self.recipes.iter().filter(|(_, r)| r.like == Some(Place::Adt(i)));
            for (place, _) in like {
                if let Place::Adt(other) = *place {
                    if seen.insert(other) {
                        todo.push(other);
                    }
                }
            }
        }
        let adt_of = |lab: &Lab, i: u32| match lab.row_at(Place::Adt(i)).map(|row| &**row) {
            Some(Row::Adt(adt)) => Some(adt.clone()),
            _ => None,
        };
        let mut found: FxHashMap<AdtId, Box<[Variance]>> = FxHashMap::default();
        for &i in &all {
            let (Some(adt), Some(number)) = (adt_of(self, i), self.items.get(i)) else {
                continue;
            };
            found.insert(AdtId(number), self.template.world.variances_by_decree(AdtId(i), &adt));
        }
        loop {
            let mut has_changed = false;
            for &i in &all {
                let (Some(adt), Some(number)) = (adt_of(self, i), self.items.get(i)) else {
                    continue;
                };
                let mut mine = found[&AdtId(number)].clone();
                for field in &adt.fields {
                    self.note_uses(field.written, Variance::Covariant, &found, &mut mine);
                }
                has_changed |= found[&AdtId(number)] != mine;
                found.insert(AdtId(number), mine);
            }
            if !has_changed {
                break;
            }
        }
        let mut different = vec![];
        for &i in &all {
            let (Some(mut adt), Some(number)) = (adt_of(self, i), self.items.get(i)) else {
                continue;
            };
            let new = found.remove(&AdtId(number)).expect("worked out");
            if adt.variances != new {
                adt.variances = new;
                let row = Arc::new(Row::Adt(adt));
                self.rows.insert(Place::Adt(i), (Place::Adt(number), row.clone()));
                self.by_number.insert(Place::Adt(number), row);
                different.push(i);
            }
        }
        different
    }
    fn note_uses(&self, term: Term, at: Variance, known: &FxHashMap<AdtId, Box<[Variance]>>, mine: &mut [Variance]) {
        let terms = &self.tables.terms;
        let kind = terms.kind(term);
        if let Kind::Param(i) | Kind::Named(i) = kind {
            if let Some(mine) = mine.get_mut(i as usize) {
                *mine = both(*mine, at);
            }
        }
        let of_adt: &[Variance] = match kind {
            Kind::Adt(id) => match known.get(&id) {
                Some(found) => found,
                None => self.adt(id).map_or(&[], |adt| &adt.variances),
            },
            _ => &[],
        };
        let children = terms.children(term);
        for (i, &child) in children.iter().enumerate() {
            let inner = Variance::of_child(kind, i, children.len(), of_adt);
            self.note_uses(child, at.within(inner), known, mine);
        }
    }

    fn enter_impl(&mut self, id: ImplId, row: &Impl) {
        let row_head = row.head;
        let terms = Terms::new(&self.tables.terms);
        let head = Head::of(&terms, terms.child(row.head.erased, 0));
        let bucket = self.buckets.entry((row.of, head)).or_default();
        bucket.add(&terms, row.head.erased, id);
        // For a look at what the order does: as in the template, and not by when each came.
        if self.is_in_order {
            let mut all: Vec<ImplId> = bucket.all().collect();
            all.sort_by_key(|id| self.impls.back(id.0));
            *bucket = Bucket::default();
            for id in all {
                let row = self.by_number.get(&Place::Impl(id.0)).map(|row| &**row);
                let head = if let Some(Row::Impl(other)) = row {
                    other.head
                } else {
                    row_head
                };
                bucket.add(&terms, head.erased, id);
            }
        }
        if !row.wider.is_empty() {
            *self.special.entry(row.of).or_default() += 1;
        }
    }
    fn leave_impl(&mut self, id: ImplId, row: &Impl) {
        let terms = Terms::new(&self.tables.terms);
        let key = (row.of, Head::of(&terms, terms.child(row.head.erased, 0)));
        let bucket = self.buckets.get_mut(&key).expect("it was entered");
        bucket.remove(id);
        if bucket.is_empty() {
            self.buckets.remove(&key);
        }
        if !row.wider.is_empty() {
            let special = self.special.get_mut(&row.of).expect("it was entered");
            *special -= 1;
            if *special == 0 {
                self.special.remove(&row.of);
            }
        }
    }
    fn hold_row(&mut self, row: &Row, is_held: bool) {
        if !self.tables.has_edits() {
            return;
        }
        let mut terms = vec![];
        row.each_term(&mut |term| terms.push(term));
        for term in terms {
            if is_held {
                self.tables.hold(Held::Term(term));
            } else {
                self.tables.release(Held::Term(term));
            }
        }
    }
    /// All that the rows in force hold, for the check.
    pub fn held_by_rows(&self) -> Vec<Held> {
        let mut held = vec![];
        self.rows
            .values()
            .for_each(|(_, row)| row.each_term(&mut |term| held.push(Held::Term(term))));
        held.extend(self.envs.values().map(|&env| Held::Env(env)));
        held
    }
    pub fn begin_edits(&mut self) {
        self.tables.begin_edits();
        let rows: Vec<Arc<Row>> = self.rows.values().map(|(_, row)| row.clone()).collect();
        rows.iter().for_each(|row| self.hold_row(row, true));
        let envs: Vec<EnvId> = self.envs.values().copied().collect();
        envs.into_iter().for_each(|env| self.tables.hold(Held::Env(env)));
    }

    /// Puts rows in force that may differ from those that are, and tells the solver's tables.
    pub fn put_in_force(&mut self, rows: Vec<(Place, Option<Arc<Row>>)>) -> Effects {
        self.tables.absorb();
        let mut had_special: FxHashMap<TraitId, bool> = FxHashMap::default();
        let mut olds: Vec<(Place, Option<(Place, Arc<Row>)>)> = vec![];
        // All rows first, so that nobody sees half of an edit.
        for (place, row) in &rows {
            let numbered = self.numbered(*place);
            let old = self.rows.remove(place);
            for row in old.iter().map(|(_, row)| row).chain(row) {
                if let Row::Impl(x) = &**row {
                    let has = self.special.contains_key(&x.of);
                    had_special.entry(x.of).or_insert(has);
                }
            }
            if let Some((number, old)) = &old {
                self.by_number.remove(number);
                if let (Row::Impl(x), Place::Impl(id)) = (&**old, number) {
                    self.leave_impl(ImplId(*id), x);
                }
            }
            olds.push((*place, old));
            if let (Some(row), Some(number)) = (row, numbered) {
                self.hold_row(row, true);
                self.rows.insert(*place, (number, row.clone()));
                if let (Row::Impl(x), Place::Impl(id)) = (&**row, number) {
                    self.enter_impl(ImplId(id), x);
                }
                self.by_number.insert(number, row.clone());
            }
        }
        let places: Vec<Place> = rows.iter().map(|(place, _)| *place).collect();
        // Before the variances are worked out the rows have none; the old ones had theirs.
        let of_variances = self.work_out_variances(&places);
        let start = Instant::now();
        let mut effects = self.tell(&olds, &of_variances);
        effects.telling = start.elapsed();
        for (of, had) in had_special {
            if had != self.special.contains_key(&of) {
                self.tell_one(Read::of(ReadKind::Special, of.0), &mut effects);
            }
        }
        for (_, old) in olds {
            if let Some((_, old)) = old {
                self.hold_row(&old, false);
            }
        }
        effects
    }
    fn study(&self, read: Read, effects: &mut Effects) {
        if !self.is_studied {
            return;
        }
        let study = effects.study.get_or_insert_with(Study::default);
        let tables = &self.tables;
        study
            .by_lists
            .extend(tables.reached_by(&tables.affected_by(read, false), false));
        study.by_goals.extend(tables.reached_by(&tables.affected_by(read, true), true));
    }
    fn tell_one(&mut self, read: Read, effects: &mut Effects) {
        self.study(read, effects);
        effects.emptied += self.tables.change(read);
        effects.changed.push(read);
    }
    fn tell(&mut self, olds: &[(Place, Option<(Place, Arc<Row>)>)], of_variances: &[u32]) -> Effects {
        let mut effects = Effects::default();
        let one = |kind, number| Read::of(kind, number);
        // Items whose declarations decide about marks, by their places in the template.
        let mut marks: Vec<u32> = vec![];
        let mut kinds: FxHashSet<Kind> = FxHashSet::default();
        for (place, old) in olds {
            let new = self.rows.get(place).cloned();
            let (old_number, new_number) = (old.as_ref().map(|x| x.0), new.as_ref().map(|x| x.0));
            if old_number == new_number && old == &new {
                continue;
            }
            let (old_row, new_row) = (old.as_ref().map(|x| &*x.1), new.as_ref().map(|x| &*x.1));
            // One that has another number is another one.
            let is_other = old_number != new_number;
            let mut numbers: Vec<Place> = old_number.into_iter().chain(new_number).collect();
            numbers.dedup();
            for number in numbers {
                match number {
                    Place::Trait(n) => {
                        self.tell_one(one(ReadKind::Trait, n), &mut effects);
                        kinds.insert(Kind::Trait(TraitId(n)));
                    }
                    Place::Assoc(n) => self.tell_one(one(ReadKind::Assoc, n), &mut effects),
                    Place::Adt(n) => {
                        let (Some(Row::Adt(a)), Some(Row::Adt(b)), false) = (old_row, new_row, is_other) else {
                            self.tell_one(one(ReadKind::Adt, n), &mut effects);
                            self.tell_one(one(ReadKind::Inside, n), &mut effects);
                            marks.extend(place.item());
                            kinds.insert(Kind::Adt(AdtId(n)));
                            continue;
                        };
                        // Variances are told apart, as they may change in rows that do not.
                        if a.clauses != b.clauses {
                            self.tell_one(one(ReadKind::Adt, n), &mut effects);
                        }
                        if (&a.fields, a.sized, a.meta_sized, a.last, a.discriminant)
                            != (&b.fields, b.sized, b.meta_sized, b.last, b.discriminant)
                        {
                            self.tell_one(one(ReadKind::Inside, n), &mut effects);
                        }
                        if a.clauses != b.clauses || a.sized != b.sized {
                            marks.extend(place.item());
                            kinds.insert(Kind::Adt(AdtId(n)));
                        }
                        if a.variances != b.variances && !of_variances.contains(&place.item().expect("a type")) {
                            unreachable!("the variances of a changed row are worked out anew");
                        }
                    }
                    Place::Opaque(n) => match (old_row, new_row, is_other) {
                        (Some(Row::Opaque(a)), Some(Row::Opaque(b)), false) => {
                            if a.hidden != b.hidden {
                                self.tell_one(one(ReadKind::Hidden, n), &mut effects);
                            }
                            if (&a.bounds, &a.inner_bounds, &a.clauses) != (&b.bounds, &b.inner_bounds, &b.clauses) {
                                self.tell_one(one(ReadKind::Opaque, n), &mut effects);
                            }
                        }
                        _ => {
                            self.tell_one(one(ReadKind::Hidden, n), &mut effects);
                            self.tell_one(one(ReadKind::Opaque, n), &mut effects);
                        }
                    },
                    Place::Function(n) => {
                        self.tell_one(one(ReadKind::Function, n), &mut effects);
                        kinds.insert(Kind::Function(FnId(n)));
                    }
                    Place::Coroutine(n) => {
                        self.tell_one(one(ReadKind::Coroutine, n), &mut effects);
                        self.tell_one(one(ReadKind::Resting, n), &mut effects);
                    }
                    Place::Impl(n) => self.tell_one(one(ReadKind::Impl, n), &mut effects),
                    Place::Bounds(_) => {}
                }
            }
            if let Place::Bounds(item) = *place {
                let env = new_row.map(|row| {
                    let Row::Bounds(clauses) = row else {
                        unreachable!("bounds")
                    };
                    self.tables.envs.add(&self.tables.terms, clauses.clone())
                });
                self.tables.absorb();
                let old = self.envs.remove(&item);
                if self.tables.has_edits() {
                    env.into_iter().for_each(|env| self.tables.hold(Held::Env(env)));
                    old.into_iter().for_each(|env| self.tables.release(Held::Env(env)));
                }
                if env != old {
                    effects.bounds.push(item);
                }
                self.envs.extend(env.map(|env| (item, env)));
            }
            let header = |row: Option<&Row>| match row {
                Some(Row::Impl(x)) => Some((x.head, x.of, x.is_default, x.is_negative, x.krate)),
                _ => None,
            };
            let (old_header, new_header) = (header(old_row), header(new_row));
            if old_header != new_header || is_other {
                for (head, of, ..) in old_header.into_iter().chain(new_header) {
                    self.tell_impl(of, head, &mut effects);
                }
            }
        }
        for &item in of_variances {
            // Of rows that were not made again as well.
            if let Some(number) = self.items.get(item) {
                let was = olds.iter().find(|(place, _)| *place == Place::Adt(item));
                let old = was.and_then(|(_, old)| old.as_ref()).map(|(_, row)| &**row);
                let new = self.row_at(Place::Adt(item)).map(|row| &**row);
                let same = matches!((old, new), (Some(Row::Adt(a)), Some(Row::Adt(b))) if a.variances == b.variances);
                if was.is_none() || !same {
                    self.tell_one(one(ReadKind::Adt, number), &mut effects);
                }
            }
        }
        self.tell_marks(marks, kinds, &mut effects);
        effects
    }
    fn tell_impl(&mut self, of: TraitId, head: Scheme, effects: &mut Effects) {
        let terms = Terms::new(&self.tables.terms);
        let of_type = Head::of(&terms, terms.child(head.erased, 0));
        // Also of a trait that is gone by now: then all answers about it are emptied for that.
        let is_auto = self.trait_(of).is_none_or(|t| t.is_auto);
        self.study(
            match of_type {
                Some(head) => Read::bucket(of, head),
                None => Read::of(ReadKind::Blanket, of.0),
            },
            effects,
        );
        let asker = Asker::new(&*self, Rules::Old, Mode::Check);
        let affected = self
            .tables
            .readers_of_impl(of, of_type, is_auto, |goal| asker.may_fit(head.erased, goal));
        effects.emptied += self.tables.change_these(affected);
        effects.changed.push(match of_type {
            Some(head) => Read::bucket(of, head),
            None => Read::of(ReadKind::Blanket, of.0),
        });
    }
    /// A type may be `Sized`, or make sense, because of the declarations of others.
    fn tell_marks(&mut self, mut todo: Vec<u32>, mut kinds: FxHashSet<Kind>, effects: &mut Effects) {
        if kinds.is_empty() {
            return;
        }
        let mut seen: FxHashSet<u32> = todo.iter().copied().collect();
        while let Some(item) = todo.pop() {
            for &place in self.template.naming.get(&item).into_iter().flatten() {
                let Place::Adt(other) = place else { continue };
                let Some((Place::Adt(number), _)) = self.rows.get(&place) else {
                    continue;
                };
                kinds.insert(Kind::Adt(AdtId(*number)));
                if seen.insert(other) {
                    todo.push(other);
                }
            }
        }
        // A trait counts only as that of a `dyn` type.
        let is_changed = |kind: Kind| match kind {
            Kind::DynTrait(id, _) => kinds.contains(&Kind::Trait(id)),
            kind => kinds.contains(&kind),
        };
        let start = Instant::now();
        effects.changed.extend(self.tables.change_marks(is_changed));
        effects.for_marks = Some(start.elapsed());
        for kind in &kinds {
            if let Kind::Adt(id) = kind {
                self.tell_one(Read::of(ReadKind::MarksOf, id.0), effects);
            }
        }
    }
    /// What the recipe says that is behind an opaque type.
    pub fn hidden_as_written(&self, item: u32, translator: &mut Translator) -> Option<Scheme> {
        let place = Place::Opaque(item);
        let recipe = self.recipes.get(&place).copied().unwrap_or_default();
        match self.template.row(place, recipe)? {
            Row::Opaque(row) => row.hidden.map(|s| translator.part(s)),
            _ => None,
        }
    }
    pub fn env_of(&self, item: Option<u32>) -> EnvId {
        item.and_then(|item| self.envs.get(&item).copied()).unwrap_or(Envs::EMPTY)
    }
    /// The number of an impl in the template.
    pub fn impl_of_template(&self, id: ImplId) -> u32 {
        self.impls.back(id.0)
    }
}

macro_rules! rows {
    ($($name:ident $id:ident $place:ident $row:ident;)*) => {
        $(fn $name(&self, id: $id) -> Option<&$row> {
            match self.by_number.get(&Place::$place(id.0)).map(|row| &**row) {
                Some(Row::$place(row)) => Some(row),
                _ => None,
            }
        })*
    };
}
impl Items for Lab {
    fn terms(&self) -> &Global {
        &self.tables.terms
    }
    fn envs(&self) -> &Envs {
        &self.tables.envs
    }
    fn known(&self, rules: Rules, mode: Mode) -> &Known {
        &self.tables.known[Known::index(rules, mode)]
    }
    rows! {
        trait_ TraitId Trait Trait;
        assoc AssocId Assoc Assoc;
        adt AdtId Adt Adt;
        opaque OpaqueId Opaque Opaque;
        signature FnId Function FnItem;
        coroutine CoroutineId Coroutine Coroutine;
    }
    fn impl_(&self, id: ImplId) -> &Impl {
        match self.by_number.get(&Place::Impl(id.0)).map(|row| &**row) {
            Some(Row::Impl(row)) => row,
            _ => panic!("the impl {id:?} is gone, and somebody asks for it"),
        }
    }
    fn impls(&self, of: TraitId, head: Option<Head>) -> &Bucket {
        self.buckets.get(&(of, head)).unwrap_or(&self.no_impls)
    }
    fn has_special(&self, of: TraitId) -> bool {
        self.special.contains_key(&of)
    }
    fn lang(&self) -> &Lang {
        &self.lang
    }
    fn crate_of(&self, item: Item) -> CrateId {
        let world = &self.template.world;
        if let Item::Impl(id) = item {
            return world.crate_of(Item::Impl(ImplId(self.impls.back(id.0))));
        }
        world.crate_of(Item::Adt(AdtId(self.items.back(world.number_of(item).0))))
    }
    fn name(&self, item: Item) -> String {
        if let Item::Impl(id) = item {
            return format!("impl {}", self.impls.back(id.0));
        }
        match self.items.back(self.template.world.number_of(item).0) {
            u32::MAX => "GONE".to_string(),
            i => self.template.name(i).to_string(),
        }
    }
}
