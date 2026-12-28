//! What a project consists of, as it was read, and what an edit makes of its rows. The template itself never changes:
//! worlds are made of it, by saying for each row how it differs. So two worlds with the same recipes say the same,
//! though their terms and items have other numbers.
use derust_traits::{ids::*, items::*, term::*};
use derust_traits_world::{ItemNumber, World};
use rustc_hash::{FxHashMap, FxHashSet};
use std::collections::BTreeMap;

/// Which row of the template. An impl by its own number, all others by that of the item.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum Place {
    Trait(u32),
    Assoc(u32),
    Adt(u32),
    Opaque(u32),
    Function(u32),
    Coroutine(u32),
    Impl(u32),
    /// The bounds in scope within an item.
    Bounds(u32),
}
impl Place {
    /// The item that is gone if this row is.
    pub fn item(self) -> Option<u32> {
        match self {
            Place::Trait(i) | Place::Assoc(i) | Place::Adt(i) | Place::Opaque(i) => Some(i),
            Place::Function(i) | Place::Coroutine(i) => Some(i),
            Place::Impl(_) | Place::Bounds(_) => None,
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum Row {
    Trait(Trait),
    Assoc(Assoc),
    Adt(Adt),
    Opaque(Opaque),
    Function(FnItem),
    Coroutine(Coroutine),
    Impl(Impl),
    Bounds(Vec<Scheme>),
}

/// How a row differs from the template.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub struct Recipe {
    pub is_gone: bool,
    /// Parts of it are those of this row.
    pub like: Option<Place>,
    /// Without this one of the bounds, fields and what else it has, counted on past the end.
    pub without: Option<u32>,
    /// The other way round in what is a yes or no: `dyn` compatible, callable, movable, a negative impl.
    pub is_flipped: bool,
}
impl std::fmt::Debug for Recipe {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if *self == Recipe::default() {
            return write!(f, "as it was");
        }
        let gone = if self.is_gone { "gone " } else { "" };
        let flipped = if self.is_flipped { "flipped " } else { "" };
        write!(f, "{gone}{flipped}")?;
        self.like.iter().try_for_each(|other| write!(f, "like {other:?} "))?;
        self.without.iter().try_for_each(|n| write!(f, "without {n}"))
    }
}
pub type Recipes = BTreeMap<Place, Recipe>;

pub struct Template {
    pub world: World,
    pub rows: BTreeMap<Place, Row>,
    /// The rows that name an item.
    pub naming: FxHashMap<u32, Vec<Place>>,
    /// Items that the solver itself knows: they stay.
    pub fixed: FxHashSet<u32>,
}

/// The item that a term of this kind names.
pub fn item_of(kind: Kind) -> Option<u32> {
    Some(match kind {
        Kind::Adt(AdtId(i)) | Kind::Foreign(ForeignId(i)) | Kind::Function(FnId(i)) | Kind::Closure(ClosureId(i)) => i,
        Kind::AsyncClosure(AsyncClosureId(i)) | Kind::Coroutine(CoroutineId(i)) | Kind::Witness(CoroutineId(i)) => i,
        Kind::DynTrait(TraitId(i), _) | Kind::DynAssoc(AssocId(i), _) | Kind::DynAuto(TraitId(i)) => i,
        Kind::Assoc(AssocId(i)) | Kind::Opaque(OpaqueId(i)) | Kind::Alias(AliasId(i)) => i,
        Kind::Unevaluated(ConstId(i)) => i,
        Kind::Trait(TraitId(i)) | Kind::NotTrait(TraitId(i)) | Kind::DynCompatible(TraitId(i)) => i,
        _ => return None,
    })
}
/// The same kind with another item.
pub fn with_item(kind: Kind, i: u32) -> Kind {
    match kind {
        Kind::Adt(_) => Kind::Adt(AdtId(i)),
        Kind::Foreign(_) => Kind::Foreign(ForeignId(i)),
        Kind::Function(_) => Kind::Function(FnId(i)),
        Kind::Closure(_) => Kind::Closure(ClosureId(i)),
        Kind::AsyncClosure(_) => Kind::AsyncClosure(AsyncClosureId(i)),
        Kind::Coroutine(_) => Kind::Coroutine(CoroutineId(i)),
        Kind::Witness(_) => Kind::Witness(CoroutineId(i)),
        Kind::DynTrait(_, n) => Kind::DynTrait(TraitId(i), n),
        Kind::DynAssoc(_, n) => Kind::DynAssoc(AssocId(i), n),
        Kind::DynAuto(_) => Kind::DynAuto(TraitId(i)),
        Kind::Assoc(_) => Kind::Assoc(AssocId(i)),
        Kind::Opaque(_) => Kind::Opaque(OpaqueId(i)),
        Kind::Alias(_) => Kind::Alias(AliasId(i)),
        Kind::Unevaluated(_) => Kind::Unevaluated(ConstId(i)),
        Kind::Trait(_) => Kind::Trait(TraitId(i)),
        Kind::NotTrait(_) => Kind::NotTrait(TraitId(i)),
        Kind::DynCompatible(_) => Kind::DynCompatible(TraitId(i)),
        other => other,
    }
}

impl Row {
    /// Every term in it.
    pub fn each_term(&self, f: &mut impl FnMut(Term)) {
        let mut schemes = |all: &[Scheme]| {
            for s in all {
                f(s.erased);
                f(s.written);
            }
        };
        match self {
            Row::Trait(x) => {
                schemes(&x.supers);
                schemes(&x.clauses);
            }
            Row::Assoc(x) => {
                schemes(&x.bounds);
                schemes(&x.inner_bounds);
                schemes(&x.clauses);
            }
            Row::Adt(x) => {
                schemes(&x.fields);
                schemes(&x.clauses);
                [x.sized, x.meta_sized, x.last].iter().flatten().for_each(|s| schemes(&[*s]));
                x.discriminant.into_iter().for_each(f);
            }
            Row::Opaque(x) => {
                x.hidden.iter().for_each(|s| schemes(&[*s]));
                schemes(&x.bounds);
                schemes(&x.inner_bounds);
                schemes(&x.clauses);
            }
            Row::Function(x) => {
                schemes(&[x.signature]);
                schemes(&x.clauses);
            }
            Row::Coroutine(x) => schemes(&x.hidden),
            Row::Impl(x) => {
                schemes(&[x.head]);
                schemes(&x.clauses);
                x.values.values().filter_map(|v| v.value).for_each(|s| schemes(&[s]));
            }
            Row::Bounds(x) => schemes(x),
        }
    }
}

/// Takes out the `n`-th of several lists that follow each other.
fn take_nth(mut n: usize, lists: &mut [&mut Vec<Scheme>]) {
    let len: usize = lists.iter().map(|l| l.len()).sum();
    if len == 0 {
        return;
    }
    n %= len;
    for list in lists {
        if n < list.len() {
            list.remove(n);
            return;
        }
        n -= list.len();
    }
}

impl Template {
    pub fn new(world: World) -> Template {
        let mut rows = BTreeMap::new();
        world
            .all_traits()
            .for_each(|(id, x)| drop(rows.insert(Place::Trait(id.0), Row::Trait(x.clone()))));
        world
            .all_assocs()
            .for_each(|(id, x)| drop(rows.insert(Place::Assoc(id.0), Row::Assoc(x.clone()))));
        world
            .all_adts()
            .for_each(|(id, x)| drop(rows.insert(Place::Adt(id.0), Row::Adt(x.clone()))));
        world
            .all_opaques()
            .for_each(|(id, x)| drop(rows.insert(Place::Opaque(id.0), Row::Opaque(x.clone()))));
        world
            .all_functions()
            .for_each(|(id, x)| drop(rows.insert(Place::Function(id.0), Row::Function(x.clone()))));
        world
            .all_coroutines()
            .for_each(|(id, x)| drop(rows.insert(Place::Coroutine(id.0), Row::Coroutine(x.clone()))));
        world
            .all_impls()
            .for_each(|(id, x)| drop(rows.insert(Place::Impl(id.0), Row::Impl(x.clone()))));
        world
            .all_bounds()
            .for_each(|(item, x)| drop(rows.insert(Place::Bounds(item.0), Row::Bounds(x.to_vec()))));

        let lang = world.lang();
        let mut fixed: FxHashSet<u32> = [lang.sized, lang.copy, lang.future]
            .into_iter()
            .flatten()
            .map(|id| id.0)
            .collect();
        fixed.extend(lang.dyn_metadata.map(|id| id.0));
        fixed.extend(world.all_traits().filter(|(_, x)| x.lang.is_some()).map(|(id, _)| id.0));
        fixed.extend(world.all_assocs().filter(|(_, x)| x.lang.is_some()).map(|(id, _)| id.0));

        let mut this = Template { world, rows, naming: FxHashMap::default(), fixed };
        for (&place, row) in &this.rows {
            let mut named = this.items_in(row);
            match row {
                Row::Trait(x) => named.extend(x.items.iter().map(|id| id.0)),
                Row::Assoc(x) => drop(named.insert(x.of.0)),
                Row::Impl(x) => named.extend(x.values.keys().map(|id| id.0)),
                _ => {}
            }
            for item in named {
                this.naming.entry(item).or_default().push(place);
            }
        }
        this.naming.values_mut().for_each(|all| all.sort());
        this
    }
    /// All items that the terms of a row name.
    fn items_in(&self, row: &Row) -> FxHashSet<u32> {
        let mut found = FxHashSet::default();
        row.each_term(&mut |term| self.items_in_term(term, &mut found));
        found
    }
    pub fn items_in_term(&self, term: Term, found: &mut FxHashSet<u32>) {
        let terms = self.world.terms();
        let (mut todo, mut seen) = (vec![term], FxHashSet::default());
        while let Some(term) = todo.pop() {
            if seen.insert(term) {
                found.extend(item_of(terms.kind(term)));
                todo.extend(terms.children(term));
            }
        }
    }
    /// How many steps a search may take. Small random worlds have types without end; there a fresh start must not take
    /// long to give up.
    pub fn fuel(&self) -> u64 {
        if self.rows.len() < 1000 {
            std::env::var("FUEL").map_or(20_000, |fuel| fuel.parse().expect("a number"))
        } else {
            derust_traits::solve::Settings::default().fuel
        }
    }
    pub fn name(&self, item: u32) -> &str {
        self.world.path(ItemNumber(item))
    }

    /// The row by this recipe, still in the terms of the template. `None`: there is none.
    pub fn row(&self, place: Place, recipe: Recipe) -> Option<Row> {
        if recipe.is_gone {
            return None;
        }
        let mut row = self.rows.get(&place)?.clone();
        let like = recipe.like.and_then(|place| self.rows.get(&place));
        let without = recipe.without.map(|n| n as usize);
        let is_flipped = recipe.is_flipped;
        match (&mut row, like) {
            (Row::Trait(x), like) => {
                if let Some(Row::Trait(other)) = like.filter(|_| x.lang.is_none()) {
                    if other.params == x.params && other.lang.is_none() {
                        (x.supers, x.clauses) = (other.supers.clone(), other.clauses.clone());
                    }
                }
                if let Some(n) = without {
                    let before = x.supers.clone();
                    take_nth(n, &mut [&mut x.supers]);
                    if let Some(gone) = before.iter().find(|s| !x.supers.contains(s)) {
                        x.clauses.retain(|s| s != gone);
                    }
                }
                x.is_dyn_compatible ^= is_flipped && x.lang.is_none();
            }
            (Row::Assoc(x), _) => {
                if let Some(n) = without {
                    take_nth(n, &mut [&mut x.bounds, &mut x.inner_bounds, &mut x.clauses]);
                }
            }
            (Row::Adt(x), like) => {
                if let Some(Row::Adt(other)) = like {
                    if other.params == x.params && !x.is_phantom && !other.is_phantom {
                        x.fields = other.fields.clone();
                        (x.sized, x.meta_sized, x.last) = (other.sized, other.meta_sized, other.last);
                    }
                }
                if let Some(n) = without {
                    let last = x.last;
                    take_nth(n, &mut [&mut x.clauses, &mut x.fields]);
                    if last.is_some_and(|last| !x.fields.contains(&last)) {
                        (x.sized, x.meta_sized, x.last) = (None, None, x.fields.last().copied());
                    }
                }
                if is_flipped {
                    x.clauses.clear();
                }
            }
            (Row::Opaque(x), like) => {
                if let Some(Row::Opaque(other)) = like {
                    x.hidden = other.hidden;
                }
                if let Some(n) = without {
                    take_nth(n, &mut [&mut x.bounds, &mut x.inner_bounds, &mut x.clauses]);
                }
            }
            (Row::Function(x), like) => {
                if let Some(Row::Function(other)) = like {
                    x.signature = other.signature;
                }
                if let Some(n) = without {
                    take_nth(n, &mut [&mut x.clauses]);
                }
                x.is_callable ^= is_flipped;
            }
            (Row::Coroutine(x), _) => {
                if let Some(n) = without {
                    take_nth(n, &mut [&mut x.hidden]);
                }
                x.is_movable ^= is_flipped;
            }
            (Row::Impl(x), like) => {
                if let Some(Row::Impl(other)) = like {
                    if other.of == x.of {
                        for (id, value) in &mut x.values {
                            if let Some(new) = other.values.get(id) {
                                value.value = new.value;
                            }
                        }
                    }
                }
                if let Some(n) = without {
                    take_nth(n, &mut [&mut x.clauses]);
                }
                if is_flipped {
                    x.is_negative = !x.is_negative;
                    x.head = Scheme { erased: self.negated(x.head.erased), written: self.negated(x.head.written) };
                }
            }
            (Row::Bounds(x), _) => {
                if let Some(n) = without {
                    take_nth(n, &mut [x]);
                }
            }
        }
        Some(row)
    }
    fn negated(&self, head: Term) -> Term {
        let terms = self.world.terms();
        let kind = match terms.kind(head) {
            Kind::Trait(id) => Kind::NotTrait(id),
            Kind::NotTrait(id) => Kind::Trait(id),
            kind => kind,
        };
        terms.make(kind, terms.children(head))
    }
    /// Whether a term names a parameter, so that it means something only in its own row.
    pub fn is_closed(&self, scheme: Scheme) -> bool {
        let terms = self.world.terms();
        let mut todo = vec![scheme.written];
        while let Some(term) = todo.pop() {
            if matches!(terms.kind(term), Kind::Param(_) | Kind::Named(_)) {
                return false;
            }
            todo.extend(terms.children(term));
        }
        true
    }
}
