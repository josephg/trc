//! What the solver must say in small worlds. The verdicts are rustc's: programs of the same form were given to rustc
//! 1.101 where that is noted, the others follow from the language.
use derust_traits::{
    heads::Head,
    ids::{ImplId, TraitId},
    items::Items,
    known::{Known, Mode, Rules, Source, Verdict, Verdict::*},
    lifetimes::{Rule, Side},
    open::{Open, Related},
    overlap::{overlap, Observer, Overlap},
    reads::{Read, ReadKind},
    solve::{Choice, Outcome, Pending, Question, STACK},
    term::{Kind, Primitive},
    trial::{Mistake, Trial},
};
use derust_traits_world::text::{TextBody, TextWorld};

const CORE: &str = "
    trait Sized; trait Clone; trait Copy: Clone; auto trait Send; auto trait Sync;
    trait Fn<A>: FnMut<A>; trait FnMut<A>: FnOnce<A>; trait FnOnce<A> { type Output: ?Sized; }
    trait Iterator { type Item; } trait Into<T>; trait From<T>; trait Debug; trait Error: Debug;
    struct PhantomData<T: ?Sized>(); struct Box<T: ?Sized>(*const T); struct Vec<T>(Box<[T]>); struct Rc<T>(*mut T);
    struct UnsafeCell<T>(T); struct Cell<T>(UnsafeCell<T>); struct Option<T>(T); struct String(Vec<u8>);
    struct Iter<'a, T>(&'a T); struct Map<I, F>(I, F);
    impl<T: Sync + ?Sized> Send for &T; impl<T: Send + ?Sized> Send for &mut T; impl<T: Send + ?Sized> Send for Box<T>;
    impl<T> !Send for Rc<T>; impl<T: ?Sized> !Send for *mut T; impl<T> !Sync for UnsafeCell<T>;
    impl Clone for u8; impl Clone for u16; impl Clone for String; impl<T: Clone> Clone for Vec<T>; impl<T: Clone> Clone for Option<T>;
    impl<T: Clone> Clone for Box<T>; impl<T: ?Sized> Clone for &T; impl Copy for u8; impl<T: ?Sized> Copy for &T;
    impl Debug for u8; impl Debug for String; impl<T: Debug> Debug for Vec<T>; impl Error for String;
    impl<T> From<T> for T; impl From<&u8> for String; impl<T, U: From<T>> Into<U> for T;
    impl<'a, T> Iterator for Iter<'a, T> { type Item = &'a T; }
    impl<B, I: Iterator, F: FnMut<(<I as Iterator>::Item,)>> Iterator for Map<I, F> where <F as FnOnce<(<I as Iterator>::Item,)>>::Output == B { type Item = B; }
";

fn world(more: &str) -> TextWorld {
    TextWorld::new(&format!("{CORE}{more}"))
}
/// The search needs a deep stack.
fn on_deep_stack(f: impl FnOnce() + Send) {
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(STACK)
            .spawn_scoped(scope, f)
            .unwrap()
            .join()
            .unwrap();
    });
}
fn check(world: &TextWorld, params: &str, wanted: &[(&str, Verdict)]) {
    on_deep_stack(|| {
        for &(goals, verdict) in wanted {
            assert_eq!(world.verdict(params, goals), verdict, "{params} {goals}");
        }
    });
}

#[test]
fn impls_and_bounds() {
    check(
        &world(""),
        "",
        &[
            ("Vec<Vec<u8>>: Clone", Yes),
            ("Vec<Vec<bool>>: Clone", No),
            ("u8: Clone, bool: Clone", No),
            ("u8: Into<u8>", Yes),
            ("&u8: Into<String>", Yes),
            ("u8: Into<String>", No),
            ("Vec<?a>: Clone", Maybe),
            ("bool: Into<?a>", Maybe),
            ("&u8: Into<?a>", Maybe),
            ("&mut u8: Clone", No),
        ],
    );
    check(
        &world(""),
        "<T: Clone, U>",
        &[("Vec<T>: Clone", Yes), ("Vec<U>: Clone", No), ("Vec<T>: Debug", No), ("&U: Copy", Yes)],
    );
}

#[test]
fn sizes_and_types_that_make_sense() {
    let world = world("struct Sorted<T: Debug>(T); struct Tail<T: ?Sized>(u8, T);");
    let wanted = [
        ("[u8]: Sized", No),
        ("&[u8]: Sized", Yes),
        ("Tail<[u8]>: Sized", No),
        ("Tail<u8>: Sized", Yes),
        ("(u8, [u8]): Sized", No),
        ("wf Vec<[u8]>", No),
        ("wf Vec<&[u8]>", Yes),
        ("wf Sorted<u8>", Yes),
        ("wf Vec<Sorted<bool>>", No),
        ("wf Vec<?a>", Maybe),
        ("wf Sorted<Vec<?a>>", Maybe),
    ];
    check(&world, "", &wanted);
    check(&world, "<T, U: ?Sized>", &[("T: Sized", Yes), ("U: Sized", No), ("wf Vec<T>", Yes), ("wf Vec<U>", No)]);
}

#[test]
fn auto_traits_and_cycles() {
    let world = world(
        "struct List<T>(T, Option<Box<List<T>>>); struct Tree(Option<Box<Tree>>, Rc<u8>);
        trait Loop; impl<T> Loop for Vec<T> where Box<T>: Loop; impl<T> Loop for Box<T> where Vec<T>: Loop;",
    );
    let wanted = [
        ("List<u8>: Send", Yes),
        ("List<Rc<u8>>: Send", No),
        ("Tree: Send", No),
        ("Vec<u8>: Send", Yes),
        ("&Cell<u8>: Send", No),
        ("Cell<u8>: Send", Yes),
        // An auto trait holds if nothing speaks against it; another one needs a reason, and here there is none.
        ("Vec<u8>: Loop", TooDeep),
    ];
    check(&world, "", &wanted);
}

#[test]
fn associated_types() {
    let world = world("");
    check(
        &world,
        "",
        &[
            ("<Iter<'_, u8> as Iterator>::Item == &u8", Yes),
            ("<Iter<'_, u8> as Iterator>::Item == u8", No),
            ("<Vec<u8> as Iterator>::Item == u8", No),
            ("<fn(u8) -> String as FnOnce<(u8,)>>::Output == String", Yes),
            ("Map<Iter<'_, u8>, fn(&u8) -> String>: Iterator", Yes),
            ("Map<Iter<'_, u8>, fn(u8) -> String>: Iterator", No),
        ],
    );
    check(
        &world,
        "<I: Iterator> where <I as Iterator>::Item == u8",
        &[("<I as Iterator>::Item: Clone", Yes), ("Vec<<I as Iterator>::Item>: Debug", Yes)],
    );
    check(&world, "<I: Iterator>", &[("<I as Iterator>::Item: Clone", No), ("<I as Iterator>::Item: Sized", Yes)]);
    on_deep_stack(|| {
        let mut body = world.body("");
        let goal = body.goal("<Map<Iter<'_, u8>, fn(&u8) -> ?a> as Iterator>::Item == ?b");
        // Whether `?a` is `Sized` is not known yet; what the item is, is.
        assert_eq!(body.asker.try_all(vec![Pending::new(goal, body.env)]).verdict, Maybe);
        let string = body.ty("String");
        let a = body.ty("?a");
        assert!(body.asker.unify(a, string));
        assert_eq!(body.show("?b"), "String");
    });
}

#[test]
fn dyn_types() {
    let world = world("trait Bad: Clone;");
    let wanted = [
        ("dyn Error: Error", Yes),
        ("dyn Error: Debug", Yes),
        ("dyn Error: Clone", No),
        ("dyn Error: Send", No),
        ("Box<dyn Error + Send>: Send", Yes),
        ("Box<dyn Error>: Send", No),
        ("dyn Fn<(u8,)>: FnOnce<(u8,)>", Yes),
    ];
    check(&world, "", &wanted);
}

#[test]
fn goals_for_all_lifetimes() {
    let world = world(
        "trait Takes<A>; struct Any(); struct Static(); impl<'a> Takes<&'a u8> for Any; impl Takes<&'static u8> for Static;
        trait Pair<A, B>; struct Same(); impl<'a> Pair<&'a u8, &'a u8> for Same;",
    );
    let wanted = [
        ("for<'a> Any: Takes<&'a u8>", Yes),
        ("for<'a> Static: Takes<&'a u8>", No),
        ("Static: Takes<&u8>", Yes),
        ("for<'a> Same: Pair<&'a u8, &'a u8>", Yes),
        ("for<'a, 'b> Same: Pair<&'a u8, &'b u8>", No),
        ("for<'b> for<'a> fn(&'a u8): Fn<(&'b u8,)>", Yes),
        ("for<'b> for<'a> fn(&'static u8, &'a u8): Fn<(&'b u8, &'b u8)>", No),
    ];
    check(&world, "", &wanted);
    check(
        &world,
        "<F> where for<'a> F: Fn<(&'a u8,)>",
        &[("F: Fn<(&u8,)>", Yes), ("for<'a> F: FnOnce<(&'a u8,)>", No)],
    );
}

#[test]
fn what_never_ends_is_too_deep() {
    let world = world("trait N; struct W<T>(T); impl<T> N for W<T> where W<W<T>>: N, W<(T, T)>: N;");
    check(&world, "", &[("W<u8>: N", TooDeep), ("u8: N", No)]);
}

#[test]
fn only_questions_can_be_asked() {
    on_deep_stack(|| {
        let world = world("");
        let mut body = world.body("");
        let equal = body.goal("<Iter<'_, u8> as Iterator>::Item == &u8");
        assert!(Question::new(&body.asker.terms, equal).is_none(), "`A == B` is no question");
        let open = body.goal("Vec<?a>: Clone");
        assert!(Question::new(&body.asker.terms, open).is_none(), "nor is one with a variable");
        let assoc_type = body.asker.terms.child(equal, 0);
        let question = Question::new(&body.asker.terms, assoc_type).expect("what an associated type stands for");
        let found = body.asker.ask(question, body.env);
        assert_eq!((found.verdict, found.value), (Yes, Some(body.asker.terms.child(equal, 1))));
    });
}

#[test]
fn tries_are_taken_back() {
    let world = world("");
    let mut body = world.body("");
    let (a, b, wrong, right) = (body.ty("(?a, ?b)"), body.ty("?a"), body.ty("(u8, u8, u8)"), body.ty("(u8, String)"));
    let mixed = body.ty("(Vec<?b>, ?b)");
    assert!(!body.asker.trying_to(|asker| asker.unify(a, wrong)));
    // The first half fits before the second does not.
    let half = body.ty("(Vec<u8>, String)");
    assert!(!body.asker.trying_to(|asker| asker.unify(half, mixed)));
    assert_eq!(body.asker.shallow(b), b);
    assert!(body.asker.trying(|asker| asker.unify(a, right) && asker.shallow(b) != b));
    assert_eq!(body.show("(?a, ?b)"), "(?0, ?1)");
    assert!(body.asker.trying_to(|asker| asker.unify(a, right)));
    assert_eq!(body.show("(?a, ?b)"), "(u8, String)");
}

/// A question of a body that waits, and what it says after each binding.
#[test]
fn open_questions_wait() {
    on_deep_stack(|| {
        let world = world("");
        let mut body = world.body("");
        let mut open = Open::default();
        let goal = body.goal("Vec<Option<?a>>: Clone");
        let id = open.add(&mut body.asker, goal, body.env);
        open.run(&mut body.asker);
        assert_eq!(open.get(id).verdict, Maybe);
        assert!(!open.has_news(&body.asker));
        let (a, vec) = (body.ty("?a"), body.ty("Vec<?b>"));
        assert_eq!(open.waiting_for(&mut body.asker, a).len(), 1);
        assert!(body.asker.settle(a, vec) && open.has_news(&body.asker));
        open.run(&mut body.asker);
        assert_eq!(open.get(id).verdict, Maybe);
        let (b, bool_type) = (body.ty("?b"), body.ty("bool"));
        assert!(body.asker.settle(b, bool_type));
        open.run(&mut body.asker);
        assert_eq!(open.get(id).verdict, No);
        assert!(matches!(open.get(id).choice, Choice::Is(Source::Impl(_))));
        assert_eq!(open.count_missed(&mut body.asker), 0);
    });
}

#[test]
fn a_body_leaves_nothing_behind() {
    on_deep_stack(|| {
        let world = world("");
        let mut body = world.body("");
        let ask = |body: &mut TextBody| {
            let goal = body.goal("Map<Iter<'_, Vec<?a>>, fn(&Vec<?a>) -> ?b>: Iterator");
            let outcome = body.asker.try_all(vec![Pending::new(goal, body.env)]);
            (outcome, body.asker.counts.steps, body.show("(?a, ?b)"))
        };
        ask(&mut body);
        let mut second = world.body("");
        let fresh = ask(&mut second);
        second.asker.next_body();
        second.forget_variables();
        assert_eq!(ask(&mut second), fresh);
    });
}

/// Chains of adapters name the item of the one before several times at every link: without a memory of forms this
/// doubles with each.
#[test]
fn chains_do_not_blow_up() {
    on_deep_stack(|| {
        let world = world("");
        let mut steps = vec![];
        for len in [10, 20, 40] {
            let chain =
                (0..len).fold("Iter<'_, ?a>".to_string(), |inner, i| format!("Map<{inner}, fn(?x{i}) -> ?x{}>", i + 1));
            let mut body = world.body("");
            let goal = body.goal(&format!("{chain}: Iterator"));
            body.asker.try_all(vec![Pending::new(goal, body.env)]);
            steps.push(body.asker.counts.steps);
        }
        assert!(steps[2] < steps[0] * 40, "steps for 10, 20 and 40 links: {steps:?}");
    });
}

#[test]
fn lifetimes_of_an_answer() {
    let world = world(
        "trait Longer<A>; struct S(); impl<'a, 'b: 'a> Longer<(&'a u8, &'b u8)> for S; impl \
        Longer<&'static String> for S;",
    );
    on_deep_stack(|| {
        let rules = |goal: &str| {
            let mut body = world.body("");
            let goal = body.goal(goal);
            let question = Question::new(&body.asker.terms, goal).unwrap();
            body.asker.rules_of(question, body.env).to_vec()
        };
        // `'b: 'a`, where 'a is the first lifetime of the goal and 'b the second.
        assert_eq!(rules("S: Longer<(&u8, &u8)>"), [Rule(Side::At(1), Side::At(0))]);
        assert_eq!(rules("S: Longer<&String>"), [Rule(Side::At(0), Side::Static)]);
        assert_eq!(rules("Vec<&u8>: Clone"), []);
        // The value of the associated type has the lifetime of the type.
        let same = [Rule(Side::At(0), Side::At(1)), Rule(Side::At(1), Side::At(0))];
        let mut body = world.body("");
        let equal = body.goal("<Iter<'_, u8> as Iterator>::Item == u8");
        let assoc_type = body.asker.terms.child(equal, 0);
        let question = Question::new(&body.asker.terms, assoc_type).unwrap();
        assert_eq!(*body.asker.rules_of(question, body.env), same);
    });
}

#[test]
fn impls_that_overlap() {
    let world = TextWorld::new(
        "trait Sized; trait Clone; trait A; trait B; trait C<T>; struct S<T>(T);
        impl Clone for u8;
        impl<T: Clone> A for T; impl A for u8; impl A for S<u8>;
        impl<T> C<T> for S<T>; impl C<u8> for S<u16>; impl C<u8> for S<u8>;",
    );
    on_deep_stack(|| {
        let items = &world.world;
        let here = items.crate_of(derust_traits::ids::Item::Impl(ImplId(0)));
        let from = Observer { here, sees: None, negative_counts: false };
        let ask = |a, b| overlap(items, from, ImplId(a), ImplId(b), None);
        // `u8: Clone` holds; that `S<u8>` has it nobody can add but this crate, which has not.
        assert_eq!(ask(1, 2), Overlap::May);
        assert_eq!(ask(1, 3), Overlap::Apart);
        assert_eq!(ask(4, 5), Overlap::Apart);
        assert_eq!(ask(4, 6), Overlap::May);
    });
}

#[test]
fn threads_agree() {
    let world = world("struct Ring<T>(Option<Box<Ring<T>>>, Vec<T>);");
    let goals = [
        "Ring<u8>: Send",
        "Ring<Rc<u8>>: Send",
        "Vec<Vec<u8>>: Clone",
        "Map<Iter<'_, u8>, fn(&u8) -> u8>: Iterator",
        "&u8: Into<String>",
    ];
    let start = std::sync::Barrier::new(8);
    let ask = |first: usize| {
        start.wait();
        let mut verdicts: Vec<_> = (0..goals.len())
            .map(|i| (first + i) % goals.len())
            .map(|i| (i, world.verdict("", goals[i])))
            .collect();
        verdicts.sort_by_key(|(i, _)| *i);
        verdicts
    };
    std::thread::scope(|scope| {
        let builder = || std::thread::Builder::new().stack_size(STACK);
        let ask = &ask;
        let threads: Vec<_> = (0..8).map(|i| builder().spawn_scoped(scope, move || ask(i)).unwrap()).collect();
        for thread in threads {
            let verdicts: Vec<Verdict> = thread.join().unwrap().into_iter().map(|(_, v)| v).collect();
            assert_eq!(verdicts, [Yes, No, Yes, Yes, Yes]);
        }
    });
    let known = world.world.known(Rules::Old, Mode::Check);
    let mut seen = std::collections::HashSet::new();
    known.each(|_, answer| assert!(seen.insert((answer.goal, answer.env)), "one answer for each question"));
    assert_eq!(seen.len(), known.len());
    assert_ne!(Known::index(Rules::Old, Mode::Check), Known::index(Rules::Old, Mode::Code));
}

// ---- is a subtype of

/// What a body does with its types. Texts as in `TextBody::ty`.
enum Do {
    /// The first must be a subtype of the second: `let y = x;`, `x = value;`.
    Sub(&'static str, &'static str),
    /// The types that are known when something is looked up on them.
    Look(&'static str, &'static str),
}

/// Whether all of it goes through. Each program was given to rustc 1.101, which accepts it if this says so.
fn play(events: &[Do]) -> bool {
    let world = world("struct I<T>(Option<*mut T>);");
    let mut body = world.body("");
    let mut open = Open::default();
    for event in events {
        match *event {
            Do::Sub(sub, sup) => {
                let (sub, sup) = (body.ty(sub), body.ty(sup));
                if open.relate(&mut body.asker, sub, sup, body.env) != Related::Holds {
                    return false;
                }
            }
            Do::Look(of, known) => {
                open.run(&mut body.asker);
                assert_eq!(body.show(of), known);
            }
        }
    }
    open.run(&mut body.asker);
    open.all().iter().all(|question| question.verdict == Yes)
}
use Do::*;

/// The probe `subtype of open` of designs/body/borrowck-probes.py:
///
/// ```text
/// struct I<T>(Option<*mut T>);   fn to<T>(x: Option<T>) -> I<T>
/// let x = None; let y = x; let x = to(x); let y = to(y);
/// let a = (I::<fn(&())>(None), I::<fn(&'static ())>(None)); let mut w = (x, y); w = a;
/// ```
#[test]
fn subtype_of_open() {
    let general = "for<'a> fn(&'a ())";
    let special = "fn(&'static ())";
    let a = "(I<for<'a> fn(&'a ())>, I<fn(&'static ())>)";
    let program = [
        Sub("Option<?none>", "?x"),
        Sub("?x", "?y"),
        Sub("?x", "Option<?T1>"),
        Sub("I<?T1>", "?x2"),
        Sub("?y", "Option<?T2>"),
        Sub("I<?T2>", "?y2"),
        Sub("(?x2, ?y2)", "?w"),
        Sub(a, "?w"),
        Look("?T1", "fn(&'^0.0 ()) -> ()"),
        Look("?T2", "fn(&'_ ()) -> ()"),
    ];
    assert!(play(&program));
    // If `x` and `y` had one type, it would be refused: this is what the question is for.
    let world = world("");
    let mut body = world.body("");
    let (one, general, special) = (body.ty("?one"), body.ty(general), body.ty(special));
    assert!(body.asker.unify(one, general) && !body.asker.unify(one, special));
}

/// `let mut x = mk(); let y = x; x = String::new(); y.len();`: `y` must be known when `len` is looked up.
#[test]
fn a_supertype_is_known_at_once() {
    assert!(play(&[Sub("?x", "?y"), Sub("String", "?x"), Look("?y", "String")]));
    // And the other way round, `y = String::new(); x.len()`.
    assert!(play(&[Sub("?x", "?y"), Sub("String", "?y"), Look("?x", "String")]));
    // Within a type: `let mut x = None; let y = x; x = Some(String::new()); y.unwrap().len();`
    assert!(play(&[Sub("Option<?a>", "?y"), Sub("Option<String>", "Option<?a>"), Look("?y", "Option<String>")]));
    // In a row of three.
    assert!(play(&[Sub("?x", "?y"), Sub("?y", "?z"), Sub("Vec<?a>", "?x"), Sub("u8", "?a"), Look("?z", "Vec<u8>")]));
}

/// Known types, each pair in both directions. rustc 1.101 accepts and refuses the same programs, `let y: B = x;` with
/// `x: A`.
#[test]
fn subtypes_of_known_types() {
    let (general, special) = ("for<'a> fn(&'a u8)", "fn(&'static u8)");
    let one_way = [
        (general, special),
        ("Vec<for<'a> fn(&'a u8)>", "Vec<fn(&'static u8)>"),
        ("Box<dyn for<'a> Fn<(&'a u8,)>>", "Box<dyn Fn<(&'static u8,)>>"),
        ("fn(fn(&'static u8))", "fn(for<'a> fn(&'a u8))"),
        ("for<'a, 'b> fn(&'a u8, &'b u8) -> &'a u8", "for<'a> fn(&'a u8, &'a u8) -> &'a u8"),
        ("for<'a, 'b> fn(&mut &'a u8, &mut &'b u8)", "for<'a> fn(&mut &'a u8, &mut &'a u8)"),
    ];
    for (sub, sup) in one_way {
        assert!(play(&[Sub(sub, sup)]), "{sub} is a subtype of {sup}");
        assert!(!play(&[Sub(sup, sub)]), "{sup} is no subtype of {sub}");
    }
    let both_ways = [
        ("u8", "u8"),
        ("for<'a, 'b> fn(&'a u8, &'b u8)", "for<'a> fn(&'a u8, &'a u8)"),
        ("for<'a, 'b> fn(&'a u8, &'b u8)", "for<'a, 'b> fn(&'b u8, &'a u8)"),
    ];
    for (one, other) in both_ways {
        assert!(play(&[Sub(one, other)]) && play(&[Sub(other, one)]), "{one}, {other}");
    }
    let never = [
        ("Vec<u8>", "Vec<String>"),
        ("fn(u8)", "fn(String)"),
        ("dyn Error", "dyn Debug"),
        ("Cell<for<'a> fn(&'a u8)>", "Cell<fn(&'static u8)>"),
        ("&mut for<'a> fn(&'a u8)", "&mut fn(&'static u8)"),
        ("Cell<for<'a> fn(&'a u8, &'a u8)>", "Cell<for<'a, 'b> fn(&'a u8, &'b u8)>"),
    ];
    for (one, other) in never {
        assert!(!play(&[Sub(one, other)]) && !play(&[Sub(other, one)]), "{one}, {other}");
    }
}

/// Not general enough is not the same as not fitting: rustc goes on with it if it stands within another type, and
/// refuses it later. What was open is bound in the first case only.
#[test]
fn not_general_enough_is_told_apart() {
    let world = world("");
    let mut body = world.body("");
    let mut open = Open::default();
    let mut relate = |body: &mut TextBody, sub: &str, sup: &str| {
        let (sub, sup) = (body.ty(sub), body.ty(sup));
        open.relate(&mut body.asker, sub, sup, body.env)
    };
    assert_eq!(relate(&mut body, "(Vec<fn(&'static u8)>, u8)", "(Vec<for<'a> fn(&'a u8)>, ?a)"), Related::NotGeneral);
    assert_eq!(body.show("?a"), "u8");
    assert_eq!(relate(&mut body, "(?b, Vec<fn(&'static u8)>)", "(u8, Vec<for<'a> fn(&'a u16)>)"), Related::No);
    assert_eq!(body.show("?b"), "?1");
}

/// With `let mut x = mk(); let mut y = x;`, which each of these programs begins with. rustc 1.101 says the same.
#[test]
fn the_order_of_what_becomes_known() {
    let (general, special) = ("for<'a> fn(&'a u8)", "fn(&'static u8)");
    // `y = special; x = general;`
    assert!(play(&[Sub("?x", "?y"), Sub(special, "?y"), Sub(general, "?x")]));
    // `x = general; y = special;`: by then `y` is as general as `x`.
    assert!(!play(&[Sub("?x", "?y"), Sub(general, "?x"), Sub(special, "?y")]));
    // `x = y; x = Some(y);`: a type that holds itself.
    assert!(!play(&[Sub("?x", "?y"), Sub("?y", "?x"), Sub("Option<?y>", "?x")]));
    // `x = Some(y);`
    assert!(!play(&[Sub("?x", "?y"), Sub("Option<?y>", "?x")]));
}

#[test]
fn two_open_sides_wait() {
    on_deep_stack(|| {
        let world = world("");
        let mut body = world.body("");
        let mut open = Open::default();
        let (x, y, z) = (body.ty("?x"), body.ty("?y"), body.ty("?z"));
        assert_eq!(open.relate(&mut body.asker, x, y, body.env), Related::Holds);
        open.run(&mut body.asker);
        // It costs nothing while other things become known.
        let (steps, tries) = (body.asker.counts.steps, open.tries);
        let string = body.ty("String");
        assert!(body.asker.settle(z, string));
        open.run(&mut body.asker);
        assert_eq!((body.asker.counts.steps, open.tries), (steps, tries));
        // They are two still, also when nothing more is asked: rustc 1.101 never makes them one.
        assert_ne!(body.asker.shallow(x), body.asker.shallow(y));
        // What waits for one is what is expected of the other as well.
        let goal = body.goal("?y: Fn<(u8,)>");
        open.add(&mut body.asker, goal, body.env);
        assert_eq!(open.waiting_for(&mut body.asker, x).len(), 2);
        // At the end of a body `!` came to one of them: then the other is `!` too.
        let never = body.ty("!");
        assert!(body.asker.settle(x, never));
        open.run(&mut body.asker);
        assert_eq!(body.show("?y"), "!");
        assert_eq!(open.count_open(), 0);
    });
}

#[test]
fn what_is_related_in_a_try_is_taken_back() {
    let world = world("");
    let mut body = world.body("");
    let mut open = Open::default();
    let (x, y, z, vec) = (body.ty("?x"), body.ty("?y"), body.ty("?z"), body.ty("Vec<?z>"));
    let env = body.env;
    assert_eq!(open.relate(&mut body.asker, x, y, env), Related::Holds);
    let goal = body.goal("?z: Clone");
    open.trying(&mut body.asker, |open, asker| {
        open.add(asker, goal, env);
        assert_eq!(open.relate(asker, y, z, env), Related::Holds);
        assert_eq!(open.relate(asker, vec, x, env), Related::Holds);
        assert_ne!(asker.shallow(x), x);
    });
    assert_eq!((body.asker.shallow(x), body.asker.shallow(y), open.all().len()), (x, y, 1));
    assert!(!open.has_news(&body.asker));
    assert_eq!(open.waiting_for(&mut body.asker, z).len(), 0);
    assert_eq!(open.waiting_for(&mut body.asker, y).len(), 1);
    // One that succeeds stays, and the first question is still woken by it.
    let string = body.ty("String");
    assert!(
        !open.trying_to(&mut body.asker, |open, asker| open.relate(asker, string, x, env) == Related::Holds && false)
    );
    assert!(open.trying_to(&mut body.asker, |open, asker| open.relate(asker, string, x, env) == Related::Holds));
    open.run(&mut body.asker);
    assert_eq!(body.show("?y"), "String");
}

#[test]
#[should_panic(expected = "a try was neither kept nor undone")]
fn a_try_that_is_forgotten() {
    let world = world("");
    let body = world.body("");
    let _begun = Open::default().begin(&body.asker);
}

#[test]
#[should_panic(expected = "tries end in the wrong order")]
fn tries_that_end_in_the_wrong_order() {
    let world = world("");
    let body = world.body("");
    let mut open = Open::default();
    let (outer, _inner) = (open.begin(&body.asker), open.begin(&body.asker));
    open.keep(outer);
}

/// What does not vary is the same variable: `Cell<T>` depends on `T` in both directions.
#[test]
fn what_may_not_vary_stays_one() {
    let world = world("");
    let mut body = world.body("");
    let mut open = Open::default();
    let mut relate = |body: &mut TextBody, sub: &str, sup: &str| {
        let (sub, sup) = (body.ty(sub), body.ty(sup));
        open.relate(&mut body.asker, sub, sup, body.env)
    };
    assert_eq!(relate(&mut body, "Cell<?a>", "?b"), Related::Holds);
    assert_eq!(body.show("?b"), "Cell<?0>");
    assert_eq!(relate(&mut body, "Vec<?a>", "?c"), Related::Holds);
    assert_ne!(body.show("?c"), "Vec<?0>");
    // `&mut` does not vary either, and what a function takes varies the other way round.
    assert_eq!(relate(&mut body, "&mut ?a", "?d"), Related::Holds);
    let before = open.count_open();
    let (sub, sup) = (body.ty("fn(?e)"), body.ty("?f"));
    assert_eq!(open.relate(&mut body.asker, sub, sup, body.env), Related::Holds);
    assert_eq!(open.count_open(), before + 1);
    let waiting = open.all().last().unwrap().goal;
    assert_eq!(body.asker.terms.kind(waiting), Kind::Subtype);
}

#[test]
fn a_no_binds_nothing() {
    let world = world("");
    let mut body = world.body("");
    let mut open = Open::default();
    let (sub, sup) = (body.ty("(?a, u8)"), body.ty("(String, String)"));
    assert_eq!(open.relate(&mut body.asker, sub, sup, body.env), Related::No);
    assert_eq!(body.show("?a"), "?0");
    assert_eq!(open.all().len(), 0);
    let Outcome { verdict, .. } = body.asker.try_all(vec![]);
    assert_eq!(verdict, Yes);
}

/// All that the answer to a question has read, also through other answers.
fn reads_of(body: &mut TextBody, goal: &str) -> Vec<Read> {
    let (goal, env) = (body.goal(goal), body.env);
    body.asker.try_all(vec![Pending::new(goal, env)]);
    let known = body.of.world.known(Rules::Old, Mode::Check);
    let (mut todo, mut reads) = (vec![], vec![]);
    known.each(|id, answer| todo.extend((answer.goal == goal).then_some(id)));
    assert_eq!(todo.len(), 1, "the question has one answer");
    while let Some(id) = todo.pop() {
        for read in known.get(id).each_read(&body.asker.terms) {
            if !reads.contains(&read) {
                reads.push(read);
                todo.extend(read.as_answer().map(|(_, id)| id));
            }
        }
    }
    reads
}
/// `holds` must be so, and not be so if this mistake is made.
fn finds(world: &str, mistake: Mistake, holds: impl Fn(&TextWorld, &mut TextBody) -> bool + Sync) {
    let text = format!("{CORE}{world}");
    on_deep_stack(|| {
        for planted in [None, Some(mistake)] {
            let world = TextWorld::new(&text);
            let mut body = world.body("");
            body.asker.note_reads(true);
            body.asker.plant(Trial(planted));
            assert_eq!(holds(&world, &mut body), planted.is_none(), "{planted:?}");
        }
    });
}
fn number(world: &TextWorld, name: &str) -> u32 {
    world.world.number_of(world.named(name)).0
}

#[test]
fn a_cycle_has_read_what_its_members_read() {
    let world = "struct A(Box<B>); struct B(Box<A>, C); struct C(u8);";
    finds(world, Mistake::CycleForgets, |world, body| {
        let reads = reads_of(body, "A: Send");
        let is_read = |name| reads.contains(&Read::of(ReadKind::Inside, number(world, name)));
        assert!(is_read("A"));
        is_read("B") && is_read("C")
    });
}
/// A goal that is asked a second time in a body, now for the sake of an answer, is remembered by its form. What was
/// read for it the first time counts for the answer too.
#[test]
fn a_remembered_goal_has_read_what_it_read_the_first_time() {
    let world = "trait Find<A>; trait Has<A>; struct Pair<A, B>(A, B); struct Key(u8);
        impl<A> Find<A> for Key where Pair<Key, A>: Has<A>; impl Has<u8> for Pair<Key, u8>;
        trait Any; impl<T, A> Any for Vec<T> where Key: Find<A>;";
    finds(world, Mistake::MemoryForgets, |world, body| {
        // With a variable of the body, then with one that only the impl for `Any` has.
        let (goal, env) = (body.goal("Key: Find<?a>"), body.env);
        body.asker.try_all(vec![Pending::new(goal, env)]);
        let reads = reads_of(body, "Vec<bool>: Any");
        assert!(body.asker.counts.remembered > 0, "the test is about a goal that is remembered");
        reads.contains(&Read::of(ReadKind::Blanket, number(world, "Has")))
    });
}
/// A question that names an associated type is answered at once if it has no variables, and as if it was worked on.
#[test]
fn the_short_way_with_associated_types() {
    let world = world("trait Find<A>; struct Key(u8);");
    let params = "<I: Iterator, J: Iterator> where <I as Iterator>::Item == u8, Vec<<J as Iterator>::Item>: Debug";
    let goals = [
        ("<I as Iterator>::Item: Clone", Yes),
        ("<J as Iterator>::Item: Clone", No),
        ("<J as Iterator>::Item: Sized", Yes),
        ("Vec<<J as Iterator>::Item>: Debug", Yes),
        ("Option<<J as Iterator>::Item>: Clone", No),
        ("<Iter<'_, <J as Iterator>::Item> as Iterator>::Item: Copy", Yes),
        ("<Vec<u8> as Iterator>::Item: Clone", No),
    ];
    on_deep_stack(|| {
        for (text, verdict) in goals {
            let mut body = world.body(params);
            let (goal, env) = (body.goal(text), body.env);
            let first = body.asker.known(goal, env);
            // It has no item, so something is left to be asked: that takes the long way.
            assert_eq!(first.is_some(), text != "<Vec<u8> as Iterator>::Item: Clone", "{text}");
            assert_eq!(body.asker.known(goal, env), first, "{text}");
            let mut other = world.body(params);
            let (goal, env) = (other.goal(text), other.env);
            other.asker.settings.use_known = false;
            assert_eq!(other.asker.known(goal, env), None, "{text}");
            let long = other.asker.try_all(vec![Pending::new(goal, env)]);
            assert_eq!(long.verdict, verdict, "{text}");
            assert!(first.is_none_or(|short| short == long), "{text}: {first:?} {long:?}");
        }
    });
}
/// `{integer}: Trait` looks at the impls for each integer type.
#[test]
fn an_open_integer_has_read_the_impls_for_all_integers() {
    finds("trait Small; impl Small for u8;", Mistake::IntegersForgotten, |world, body| {
        let (goal, env) = (body.goal("?int: Small"), body.env);
        body.asker.try_all(vec![Pending::new(goal, env)]);
        let small = TraitId(number(world, "Small"));
        let reads = body.asker.take_reads();
        let is_read = |p| reads.contains(&Read::bucket(small, Head::Primitive(p)));
        assert!(!is_read(Primitive::F32));
        is_read(Primitive::U8) && is_read(Primitive::I64)
    });
}
/// What is behind an opaque type may come out differently in the middle of a build. Whoever uses an answer that hangs
/// on it, also through others or by what it says about lifetimes, has to look at it himself.
#[test]
fn what_hangs_on_an_opaque_type_says_so() {
    let world = "opaque Behind: Clone = Vec<u8>; struct Outer(Middle); struct Middle(Behind);
        trait Tr<T>; struct Plain<T>(T); impl<T: Send> Tr<T> for u8;";
    for lifetimes in [false, true] {
        finds(world, Mistake::LateUnsaid, |world, body| {
            // The first who asks works it out, the second finds it.
            let (goal, env) = (body.goal("Outer: Send"), body.env);
            let question = Question::new(&body.asker.terms, goal).unwrap();
            body.asker.ask(question, env);
            if lifetimes {
                body.asker.rules_of(question, env);
            }
            let known = world.world.known(Rules::Old, Mode::Check);
            let mut late = vec![];
            known.each(|_, answer| late.extend((answer.goal == goal).then(|| answer.is_late(lifetimes))));
            late == [true]
        });
    }
}
/// Who keeps only the upper half of a hash must still tell two kinds of things with one number apart.
#[test]
fn reads_of_two_kinds_have_two_hashes() {
    use std::hash::BuildHasher;
    let hash = |kind| rustc_hash::FxBuildHasher.hash_one(Read::of(kind, 30)) >> 32;
    let mut all: Vec<u64> = ReadKind::ALL.iter().map(|&kind| hash(kind)).collect();
    all.sort();
    all.dedup();
    assert_eq!(all.len(), ReadKind::ALL.len());
}
