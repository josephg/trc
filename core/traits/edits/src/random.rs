//! Random small worlds as text, questions about them, and edits.
use crate::{project::*, template::*};
use derust_traits::{items::Items, known::Mode};
use derust_traits_world::text::TextWorld;
use std::{fmt::Write, sync::Arc};

/// Random enough, and the same in each run.
pub struct Random(pub u64);
impl Random {
    pub fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(0x5851_F42D_4C95_7F2D).wrapping_add(0x1405_7B7E_F767_814F);
        ((self.0 >> 33) as usize) % n.max(1)
    }
    pub fn one_in(&mut self, n: usize) -> bool {
        self.below(n) == 0
    }
    pub fn pick<X: Copy>(&mut self, all: &[X]) -> X {
        all[self.below(all.len())]
    }
}

const CORE: &str = "
    trait Sized; trait Clone; trait Copy: Clone; auto trait Send; auto trait Sync;
    trait Fn<A>: FnMut<A>; trait FnMut<A>: FnOnce<A>; trait FnOnce<A> { type Output: ?Sized; }
    trait Iterator { type Item; } trait Into<T>; trait From<T>;
    struct PhantomData<T: ?Sized>(); struct Box<T: ?Sized>(*const T); struct Vec<T>(Box<[T]>); struct Rc<T>(*mut T);
    struct UnsafeCell<T>(T); struct Iter<'a, T>(&'a T); struct Map<I, F>(I, F);
    impl<T: Sync + ?Sized> Send for &T; impl<T: Send + ?Sized> Send for &mut T; impl<T: Send + ?Sized> Send for Box<T>;
    impl<T> !Send for Rc<T>; impl<T: ?Sized> !Send for *mut T; impl<T> !Sync for UnsafeCell<T>;
    impl Clone for u8; impl Copy for u8; impl<T: ?Sized> Clone for &T; impl<T: ?Sized> Copy for &T;
    impl<T: Clone> Clone for Vec<T>; impl<T: Clone> Clone for Box<T>;
    impl<T> From<T> for T; impl<T, U: From<T>> Into<U> for T;
    impl<'a, T> Iterator for Iter<'a, T> { type Item = &'a T; }
    impl<B, I: Iterator, F: FnMut<(<I as Iterator>::Item,)>> Iterator for Map<I, F>
        where <F as FnOnce<(<I as Iterator>::Item,)>>::Output == B { type Item = B; }
";

/// The names of a random world, with how many parameters each has.
struct Names {
    types: Vec<(String, usize)>,
    /// Those with an associated type have it by the name `Out`.
    traits: Vec<(String, usize, bool)>,
    /// The auto traits among them.
    autos: Vec<String>,
    /// How many opaque types, `O0` and so on.
    opaques: usize,
}
impl Names {
    fn ty(&self, r: &mut Random, params: &[&str], depth: usize) -> String {
        let leaf = depth == 0 || r.one_in(3);
        if leaf {
            if !params.is_empty() && !r.one_in(3) {
                return r.pick(params).to_string();
            }
            if self.opaques > 0 && r.one_in(3) {
                return format!("O{}", r.below(self.opaques));
            }
            return r.pick(&["u8", "bool", "u16"]).to_string();
        }
        let inner = |r: &mut Random| self.ty(r, params, depth - 1);
        match r.below(13) {
            12 => {
                let auto = r.pick(&["", " + Send", " + Sync"]);
                let (name, n, has_out) = &self.traits[r.below(self.traits.len())];
                if *has_out || self.autos.contains(name) {
                    return inner(r);
                }
                format!("dyn {name}{}{auto}", self.arguments(r, *n, params, 0))
            }
            0 => format!("&{}", inner(r)),
            1 => format!("&mut {}", inner(r)),
            2 => format!("({}, {})", inner(r), inner(r)),
            3 => format!("Vec<{}>", inner(r)),
            4 => format!("Box<{}>", inner(r)),
            5 => format!("*mut {}", inner(r)),
            6 => format!("fn({}) -> {}", inner(r), inner(r)),
            7 => format!("Iter<{}>", format_args!("'_, {}", inner(r))),
            8 => {
                let (name, n, has_out) = &self.traits[r.below(self.traits.len())];
                if !has_out || params.is_empty() {
                    return inner(r);
                }
                format!("<{} as {name}{}>::Out", r.pick(params), self.arguments(r, *n, params, 0))
            }
            _ => {
                let (name, n) = &self.types[r.below(self.types.len())];
                format!("{name}{}", self.arguments(r, *n, params, depth - 1))
            }
        }
    }
    fn arguments(&self, r: &mut Random, n: usize, params: &[&str], depth: usize) -> String {
        if n == 0 {
            return String::new();
        }
        let all: Vec<String> = (0..n).map(|_| self.ty(r, params, depth)).collect();
        format!("<{}>", all.join(", "))
    }
    /// A trait with its arguments.
    fn bound(&self, r: &mut Random, params: &[&str]) -> String {
        if r.one_in(3) {
            return r.pick(&["Clone", "Copy", "Send", "Sync", "Iterator"]).to_string();
        }
        let (name, n, _) = &self.traits[r.below(self.traits.len())];
        format!("{name}{}", self.arguments(r, *n, params, 1))
    }
    fn generics(&self, r: &mut Random, names: &[&str]) -> String {
        if names.is_empty() {
            return String::new();
        }
        let mut one = |name: &&str| match r.below(4) {
            0 => format!("{name}: {}", self.bound(r, names)),
            1 => format!("{name}: ?Sized"),
            2 if r.one_in(2) => format!("{name}: {} + 'static", self.bound(r, names)),
            2 => format!("{name}: {} + {}", self.bound(r, names), self.bound(r, names)),
            _ => name.to_string(),
        };
        let all: Vec<String> = names.iter().map(&mut one).collect();
        format!("<{}>", all.join(", "))
    }
}
const PARAMS: [&str; 3] = ["T", "U", "V"];

/// A world, and bodies that ask about it.
pub fn project(seed: u64, bodies: usize, late: bool) -> (Arc<Template>, Arc<Asked>) {
    let mut r = Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let r = &mut r;
    let (types, traits) = (3 + r.below(6), 2 + r.below(5));
    let mut names = Names {
        types: (0..types).map(|i| (format!("S{i}"), r.below(3))).collect(),
        traits: (0..traits).map(|i| (format!("Tr{i}"), r.below(2), r.one_in(2))).collect(),
        autos: vec![],
        opaques: r.below(4),
    };
    let could_be_auto = names.traits.iter().filter(|(_, n, has_out)| *n == 0 && !has_out);
    let autos: Vec<String> = could_be_auto.filter(|_| r.one_in(5)).map(|(name, ..)| name.clone()).collect();
    names.autos = autos.clone();
    let mut text = CORE.to_string();
    for (i, (name, n, has_out)) in names.traits.iter().enumerate() {
        let auto = if autos.contains(name) { "auto " } else { "" };
        let params = if *n == 0 { "" } else { "<T>" };
        // Only of those before it, so that there are no rings.
        let supers = if i > 0 && r.one_in(3) {
            let (above, m, _) = &names.traits[r.below(i)];
            format!(": {above}{}", names.arguments(r, *m, &PARAMS[..*n], 0))
        } else {
            String::new()
        };
        let body = if !has_out {
            ";".to_string()
        } else if r.one_in(3) {
            format!(" {{ type Out: {}; }}", r.pick(&["Clone", "Send", "?Sized"]))
        } else {
            " { type Out; }".to_string()
        };
        let _ = write!(text, "{auto}trait {name}{params}{supers}{body} ");
    }
    for (name, n) in &names.types {
        let params = &PARAMS[..*n];
        let fields: Vec<String> = (0..r.below(4)).map(|_| names.ty(r, params, 2)).collect();
        let last = if r.one_in(5) { vec!["[u8]".to_string()] } else { vec![] };
        let generics = names.generics(r, params);
        let _ = write!(text, "struct {name}{generics}({}); ", [fields, last].concat().join(", "));
    }
    for _ in 0..4 + r.below(3 * traits) {
        let (name, n, has_out) = &names.traits[r.below(traits)];
        let used = r.below(3);
        let params = &PARAMS[..used];
        // As in rustc: the header names each parameter, and not only in an associated type.
        let (me, arguments) = loop {
            let header = (names.ty(r, params, 2), names.arguments(r, *n, params, 1));
            if !header.0.contains("::Out") && !header.1.contains("::Out") {
                break header;
            }
        };
        let is_named = |name: &&&str| [&me, &arguments].iter().any(|text| text.contains(**name));
        let params: Vec<&str> = params.iter().filter(is_named).copied().collect();
        let params = &params[..];
        let generics = names.generics(r, params);
        let is_negative = !has_out && r.one_in(6);
        let end = if *has_out {
            format!(" {{ type Out = {}; }}", names.ty(r, params, 2))
        } else {
            ";".into()
        };
        let not = if is_negative { "!" } else { "" };
        let _ = write!(text, "impl{generics} {not}{name}{arguments} for {me}{end} ");
    }
    for _ in 0..r.below(4) {
        let (name, n) = &names.types[r.below(types)];
        let params = &PARAMS[..*n];
        let arguments = if *n == 0 {
            String::new()
        } else {
            format!("<{}>", params.join(", "))
        };
        let what = r.pick(&["Clone", "Copy", "Send", "!Send", "Sync", "!Sync"]);
        let generics = names.generics(r, params);
        let _ = write!(text, "impl{generics} {what} for {name}{arguments}; ");
    }

    // What is behind an opaque type names only those before it, so that no type holds itself.
    for i in 0..names.opaques {
        let before = Names {
            opaques: i,
            types: names.types.clone(),
            traits: names.traits.clone(),
            autos: names.autos.clone(),
        };
        let bounds = if r.one_in(2) {
            format!(": {}", r.pick(&["Clone", "Send", "Copy + Sync"]))
        } else {
            String::new()
        };
        let _ = write!(text, "opaque O{i}{bounds} = {}; ", before.ty(r, &[], 2));
    }

    // Bounds that are in scope within the types stand for those of functions.
    if std::env::var_os("SHOW").is_some() {
        println!("{}", text[CORE.len()..].replace("; ", ";\n"));
    }
    let mut world = TextWorld::new(&text);
    let mut all = vec![];
    let mut closed: Vec<Goal> = vec![];
    for _ in 0..bodies {
        let i = r.below(types);
        let (name, n) = &names.types[i];
        let within = r.one_in(2).then_some((name, *n));
        let own = &PARAMS[..within.map_or(0, |(_, n)| n)];
        let mut goals: Vec<Goal> = vec![];
        for _ in 0..1 + r.below(7) {
            // Others have asked the same.
            if within.is_none() && !closed.is_empty() && r.one_in(3) {
                goals.push(r.pick(&closed));
                continue;
            }
            // What stands for a type that is not known is a parameter behind those of the item.
            let params: Vec<&str> = own.iter().copied().chain(r.one_in(3).then_some("Open")).collect();
            let goal = match r.below(8) {
                0 => format!("wf {}", names.ty(r, &params, 3)),
                _ => format!("{}: {}", names.ty(r, &params, 3), names.bound(r, &params)),
            };
            let generics = if params.is_empty() {
                String::new()
            } else {
                format!("<{}>", params.join(", "))
            };
            let term = world.goal_with(&generics, &goal);
            let mode = if own.is_empty() && params.is_empty() && r.one_in(4) {
                Mode::Code
            } else {
                Mode::Check
            };
            let goal = Goal {
                term,
                open_from: own.len() as u32,
                mode,
                lifetimes: r.one_in(3),
                is_quick: r.one_in(4),
            };
            closed.extend((params.is_empty()).then_some(goal));
            goals.push(goal);
        }
        all.push(Body {
            within: within.map(|(name, _)| world.world.number_of(world.named(name)).0),
            goals,
        });
    }
    for (name, _) in &names.types {
        world.set_bounds(name);
    }
    // An impl for any type gives way to one that says the same of fewer.
    if r.one_in(2) {
        world.world.let_impls_specialise();
    }
    // Some of them are known only when a body is made, which asks questions for it.
    let mut hidden = vec![];
    for i in (0..names.opaques).filter(|_| late) {
        if r.one_in(4) {
            continue;
        }
        let goals = (0..1 + r.below(3)).map(|_| {
            let goal = format!("{}: {}", names.ty(r, &[], 2), names.bound(r, &[]));
            Goal {
                term: world.goal_with("", &goal),
                open_from: 0,
                mode: Mode::Check,
                lifetimes: false,
                is_quick: false,
            }
        });
        let goals = goals.collect();
        let before = Names {
            opaques: i,
            types: names.types.clone(),
            traits: names.traits.clone(),
            autos: names.autos.clone(),
        };
        let otherwise = world.goal_with("", &format!("wf {}", before.ty(r, &[], 1)));
        let otherwise = world.world.terms().children(otherwise)[0];
        hidden.push(Hidden { opaque: world.world.number_of(world.named(&format!("O{i}"))).0, goals, otherwise });
    }
    let template = Template::new(world.world);
    let of = |place: &Place| {
        if let Row::Impl(x) = &template.rows[place] {
            Some(x.of)
        } else {
            None
        }
    };
    let impls: Vec<Place> = template.rows.keys().copied().filter(|place| of(place).is_some()).collect();
    let mut pairs = vec![];
    for (i, a) in impls.iter().enumerate() {
        for b in impls[i + 1..].iter().filter(|b| of(a) == of(b)) {
            if let (Place::Impl(a), Place::Impl(b), true) = (*a, *b, r.one_in(3)) {
                pairs.push(Pair { impls: [a, b], negative_counts: r.one_in(3) });
            }
        }
    }
    (Arc::new(template), Arc::new(Asked { bodies: all, hidden, pairs }))
}

/// A world by hand, for what random ones hardly show, and the changes to be made to it, one after the other.
/// - What is behind `Behind` hangs on whether `Key: Tr` holds. Two bodies ask the same, the second finds the answer of
///   the
///   first, which hangs on it only through others.
/// - A body asks for a goal with an open type, and then once more for the sake of an answer: it is remembered.
/// - A type with an open type in it is `Sized` by its declaration, until that changes.
pub fn by_hand() -> (Arc<Template>, Arc<Asked>, Vec<(Place, Recipe)>) {
    let text = "trait Tr; struct Key(u8); impl Tr for Key;
        struct Outer(Middle); struct Middle(Behind); opaque Behind = u8;
        trait Find<A>; trait Has<A>; struct Pair<A, B>(A, B); impl<A> Find<A> for Key where Pair<Key, A>: Has<A>;
        impl Has<u8> for Pair<Key, u8>; trait Any; impl<T, A> Any for Vec<T> where Key: Find<A>;
        struct Small<T>(*const T); struct Large<T>([T]);";
    let world = TextWorld::new(&format!("{CORE}{text}"));
    let number = |name: &str| world.world.number_of(world.named(name)).0;
    let goal = |text: &str| {
        let term = world.goal_with("<Open>", text);
        Goal { term, open_from: 0, mode: Mode::Check, lifetimes: false, is_quick: false }
    };
    let bodies: Vec<Body> = [
        &["Outer: Send"][..],
        &["Outer: Send"],
        &["Vec<Outer>: Send"],
        &["Key: Find<Open>", "Vec<bool>: Any"],
        &["wf (Small<Open>, u8)"],
    ]
    .iter()
    .map(|goals| Body { within: None, goals: goals.iter().map(|text| goal(text)).collect() })
    .collect();
    let not_send = world.goal_with("", "wf Rc<u8>");
    let hidden = Hidden {
        opaque: number("Behind"),
        goals: vec![goal("Key: Tr")],
        otherwise: world.world.terms().children(not_send)[0],
    };
    let (tr, small, large) = (number("Tr"), Place::Adt(number("Small")), Place::Adt(number("Large")));
    let template = Template::new(world.world);
    let is_it = |row: &Row| matches!(row, Row::Impl(x) if x.of.0 == tr);
    let decides = *template.rows.iter().find(|(_, row)| is_it(row)).expect("the impl of `Tr`").0;
    let gone = Recipe { is_gone: true, ..Recipe::default() };
    let like = Recipe { like: Some(large), ..Recipe::default() };
    let back = Recipe::default();
    let changes =
        vec![(decides, gone), (small, like), (decides, back), (small, back), (decides, gone), (decides, back)];
    (Arc::new(template), Arc::new(Asked { bodies, hidden: vec![hidden], pairs: vec![] }), changes)
}

/// Which rows edits may change.
pub fn places(template: &Template) -> Vec<Place> {
    let is_free = |place: &Place| place.item().is_none_or(|item| !template.fixed.contains(&item));
    template.rows.keys().copied().filter(is_free).collect()
}
/// One change of a random row. A row that differs from the template goes back half of the time.
pub fn change(template: &Template, places: &[Place], recipes: &Recipes, r: &mut Random) -> (Place, Recipe) {
    if !recipes.is_empty() && r.one_in(2) {
        let at = r.below(recipes.len());
        let place = *recipes.keys().nth(at).expect("one of them");
        return (place, Recipe::default());
    }
    // Of each kind as often, though there are fewer traits than impls.
    let kinds: Vec<_> = places.iter().map(std::mem::discriminant).fold(vec![], |mut all, kind| {
        if !all.contains(&kind) {
            all.push(kind);
        }
        all
    });
    let kind = if r.one_in(2) {
        r.pick(&kinds)
    } else {
        std::mem::discriminant(&r.pick(places))
    };
    let of_kind: Vec<Place> = places.iter().copied().filter(|p| std::mem::discriminant(p) == kind).collect();
    let place = r.pick(&of_kind);
    let mut recipe = recipes.get(&place).copied().unwrap_or_default();
    let can_go = !matches!(place, Place::Assoc(_) | Place::Coroutine(_) | Place::Bounds(_));
    match r.below(6) {
        0 | 1 if can_go => recipe.is_gone = !recipe.is_gone,
        2 => {
            // One of its kind.
            let same = |other: &Place| {
                // An opaque type takes only from those before it, so that none holds itself.
                let is_before = !matches!(place, Place::Opaque(_)) || *other < place;
                std::mem::discriminant(other) == std::mem::discriminant(&place) && *other != place && is_before
            };
            let others: Vec<Place> = places.iter().copied().filter(same).filter(|&p| is_open(template, p)).collect();
            recipe.like = (!others.is_empty()).then(|| r.pick(&others));
        }
        3 => recipe.is_flipped = !recipe.is_flipped,
        _ => recipe.without = Some(r.below(64) as u32),
    }
    (place, recipe)
}
/// Whether another row may take parts of this one: what these say must not name its parameters, unless the other has
/// the same.
fn is_open(template: &Template, place: Place) -> bool {
    match &template.rows[&place] {
        Row::Impl(x) => x.values.values().filter_map(|v| v.value).all(|s| template.is_closed(s)),
        Row::Opaque(x) => x.hidden.is_some_and(|s| template.is_closed(s)),
        Row::Function(x) => template.is_closed(x.signature),
        _ => true,
    }
}
