// edition: 2024
// 64 small fns: what each drops, in order, without a panic and with one at each step that can have one. `NAME N: 1 2 !`: with a panic at step
// N (0: none); `!` is the panic.
#![allow(unused)]
use crate::values::{make, step, R};

pub trait Any {}
impl<T> Any for T {}
pub struct Two {
    a: R,
    b: R,
}
pub struct Mixed {
    a: R,
    n: i32,
}
pub enum Either {
    One(R),
    Both(Two, i32),
}
pub fn eat<T>(value: T) {
    step()
}
pub fn look<T>(value: &T) {
    step()
}
pub fn two() -> Two {
    Two { a: make(1), b: make(2) }
}
pub fn mixed() -> Mixed {
    Mixed { a: make(1), n: 7 }
}

pub struct Three(i32, i32, i32);
pub mod values {
    use std::cell::{Cell, RefCell};
    thread_local! {
        static SAID: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
        /// How many steps there were, and at which one it panics.
        static STEPS: Cell<(u32, u32)> = const { Cell::new((0, 0)) };
    }
    pub struct R(pub i32);
    impl Drop for R {
        fn drop(&mut self) {
            SAID.with(|said| said.borrow_mut().push(self.0.to_string()));
            // A second panic would end the program.
            if !std::thread::panicking() {
                step()
            }
        }
    }
    pub fn make(n: i32) -> R {
        step();
        R(n)
    }
    pub fn step() {
        let (n, at) = STEPS.get();
        STEPS.set((n + 1, at));
        if n + 1 == at {
            SAID.with(|said| said.borrow_mut().push("!".into()));
            std::panic::resume_unwind(Box::new(()))
        }
    }
    /// What `f` does with a panic at step `at`, and how many steps it took.
    pub fn told(f: fn(), at: u32) -> (String, u32) {
        STEPS.set((0, at));
        let _ = std::panic::catch_unwind(f);
        (SAID.with(|said| std::mem::take(&mut *said.borrow_mut())).join(" "), STEPS.get().0)
    }
}
pub mod drops {
    use super::*;
    pub fn end() {
        let r = make(1);
        step();
    }
    pub fn two_ends() {
        let r = make(1);
        let s = make(2);
        step();
    }
    pub fn moved() {
        let r = make(1);
        eat(r);
        step();
    }
    pub fn part() {
        let t = two();
        eat(t.a);
        step();
    }
    pub fn again() {
        let mut r = make(1);
        eat(r);
        r = make(2);
        step();
    }
    pub fn operands() {
        let t = (make(1), make(2), make(3));
        step();
    }
    pub fn block() {
        {
            let r = make(1);
            step();
        }
        let s = make(2);
        step();
    }

    // An assignment: the new value is there even if the drop of the old one panics.
    pub fn assign_made() {
        let mut x = make(1);
        x = make(2);
        step();
    }
    pub fn assign_moved() {
        let v = make(2);
        let mut x = make(1);
        x = v;
        step();
    }
    pub fn assign_field() {
        let v = make(3);
        let mut t = two();
        t.a = v;
        step();
    }
    pub fn assign_behind() {
        let v = make(2);
        let mut r = make(1);
        let x = &mut r;
        *x = v;
        step();
    }

    // What a closure takes.
    pub fn once() {
        let r = make(1);
        let f = move || eat(r);
        f();
        step();
    }
    pub fn some_left() {
        let (a, b) = (make(1), make(2));
        let f = move || {
            look(&b);
            eat(a);
            step()
        };
        f();
        step();
    }
    // A variable in each alternative, in a closure that gives away what it holds on one way only.
    pub fn alternatives_in_closure() {
        let r = make(1);
        let f = || {
            match Either::One(make(2)) {
                Either::Both(Two { b: x, .. }, 1..=50) | Either::Both(Two { a: x, .. }, _) => {
                    if 1 == 1 {
                        eat(r);
                    }
                }
                mut y => {}
            }
            step();
        };
        f();
        step();
    }
    pub fn alternatives_second() {
        let r = make(1);
        let f = || {
            match Either::Both(Two { a: make(2), b: make(3) }, 51) {
                Either::Both(Two { b: x, .. }, 1..=50) | Either::Both(Two { a: x, .. }, _) => {
                    if 1 == 1 {
                        r;
                    }
                }
                y => {}
            }
            make(4)
        };
        eat(f());
        step();
    }
    pub fn alternatives_not_given() {
        let r = make(1);
        let f = || {
            match Either::Both(Two { a: make(2), b: make(3) }, 5) {
                Either::Both(Two { b: x, .. }, 1..=50) | Either::Both(Two { a: x, .. }, _) => {
                    if 1 == 2 {
                        r;
                    }
                }
                y => {}
            }
            make(4)
        };
        eat(f());
        step();
    }
    pub fn not_called() {
        let r = make(1);
        let f = move || eat(r);
        step();
    }
    pub fn copied() {
        let m = mixed();
        let f = move || m.n;
        f();
        step();
        eat(m.a);
        step();
    }

    // How long a temporary lives.
    pub fn statement() {
        look(&make(1));
        step();
    }
    pub fn extended() {
        let x = &make(1);
        step();
    }
    pub fn reborrowed() {
        let x = &*&&make(1);
        step();
    }
    // The value of the inner `&` lives on, and what is borrowed within it does not.
    pub fn reborrowed_some() {
        let x = &*&Some(&make(1));
        step();
    }
    pub fn reborrowed_pair() {
        let x = &*&(make(1), &*&make(2));
        step();
    }
    pub fn reborrowed_field() {
        let x = &*&(1, &make(1).0);
        step();
    }
    // The condition has temporaries of its own, and a branch one that outlives them.
    pub fn extended_in_branch() {
        let x = if let Some(y) = Some(&make(1)) {
            &make(2)
        } else {
            &make(3)
        };
        step();
    }
    pub fn extended_in_else() {
        let x = if let Option::None = Some(&make(1)) {
            &make(2)
        } else {
            &make(3)
        };
        step();
    }
    pub fn extended_behind_two() {
        let x = if let Some(y) = Some(&make(1))
            && let Option::None = Some(&make(2))
        {
            &make(3)
        } else {
            &make(4)
        };
        step();
    }
    pub fn field_of_one() {
        let x = &make(1).0;
        step();
    }
    pub fn labeled() {
        let x = 'a: { &make(1).0 };
        step();
    }
    pub fn labeled_some() {
        let x = Some('a: { &make(1).0 });
        step();
    }
    pub fn labeled_brackets() {
        let x = ('a: { (&make(1).0) });
        step();
    }
    pub fn matched() {
        let n = match make(1).0 {
            0 => 1,
            n => {
                step();
                n
            }
        };
        step();
    }

    // The programs of `trial/due` on branch `core-slice`, but for those with a `Vec`, a `Box`, an array or a loop.
    impl Two {
        fn me(self) -> Two {
            Two { b: self.b, a: self.a }
        }
        fn both(a: R, b: R) -> Two {
            Two { a, b }
        }
    }
    fn id<T>(x: T) -> T {
        step();
        x
    }
    fn gone<T>(x: T) {}
    pub fn due_args() {
        let p = Two::both(make(1), {
            let t = make(2);
            make(3)
        });
        step();
    }
    pub fn due_assign() {
        let mut x = make(1);
        let y = make(2);
        x = make(3);
        step();
    }
    fn assign_flag(b: bool) {
        let mut x = make(1);
        if b {
            gone(x);
        }
        let y = make(2);
        x = make(3);
        step();
    }
    pub fn due_assign_flag() {
        assign_flag(true);
        assign_flag(false);
    }
    pub fn due_assign_part() {
        let mut p = Two { a: make(1), b: make(2) };
        let y = make(3);
        p.a = make(4);
        gone(p.b);
        p.b = make(5);
    }
    fn put(p: &mut Two, r: R) {
        p.a = r;
    }
    pub fn due_assign_ref() {
        let mut p = Two { a: make(1), b: make(2) };
        put(&mut p, make(4));
        let o = make(6);
        p.b = o;
    }
    pub fn due_base_rest() {
        Two { a: id(make(3)), ..Two { a: make(5), b: make(6) } };
        step();
    }
    pub fn due_block_value() {
        let x = {
            let a = make(1);
            let b = make(2);
            make(3)
        };
        step();
    }
    fn branches(b: bool) -> R {
        let z = make(9);
        let x = if b {
            let a = make(1);
            make(2)
        } else {
            let c = make(3);
            make(4)
        };
        x
    }
    pub fn due_branches() {
        branches(true);
        branches(false);
    }
    fn call<F: FnOnce() -> i32>(f: F) -> i32 {
        step();
        f()
    }
    pub fn due_closure_given() {
        let a = make(1);
        let b = make(2);
        let n = call(move || {
            let t = make(3);
            look(&a);
            b.0
        });
        step();
    }
    pub fn due_closure_once() {
        let a = make(1);
        let b = make(2);
        let f = move || {
            let t = make(7);
            let c = a;
            look(&b);
        };
        f();
        step();
    }
    fn some(n: i32) -> Option<R> {
        if n == 1 {
            None
        } else {
            Some(make(n))
        }
    }
    pub fn due_if_let() {
        let x = if let Some(d) = some(id(make(5)).0) {
            let q = make(6);
            d
        } else {
            make(7)
        };
        step();
    }
    pub fn due_let_temps() {
        let v = Two { a: make(2), ..id(Two { a: make(3), b: R(4) }) }.me();
        step();
    }
    pub fn due_match_temps() {
        let n = match id(make(1)).0 {
            1 => {
                let k = make(5);
                make(2)
            }
            _ => make(3),
        };
        step();
    }
    pub fn due_ops_in_struct() {
        let p = Two {
            a: {
                let t = make(1);
                make(2)
            },
            b: {
                let u = make(3);
                make(4)
            },
        };
        step();
    }
    pub fn due_options() {
        let o = Some(Two { a: make(1), b: make(2) });
        let z = make(3);
        match o {
            Some(Two { a, .. }) => look(&a),
            None => {}
        }
        step();
    }
    pub fn due_parts() {
        let p = (make(1), Two { a: make(2), b: make(3) }, make(4));
        gone(p.1.a);
        step();
    }
    pub fn due_pattern_let() {
        let Two { a, .. } = Two { a: make(1), ..Two { a: make(2), b: make(3) } };
        step();
    }
    fn returns(b: bool) -> R {
        let a = make(1);
        let c = make(2);
        if b {
            return c;
        }
        let d = make(3);
        make(4)
    }
    pub fn due_returns() {
        returns(true);
        returns(false);
    }
    pub fn due_self_store() {
        let mut v = make(1);
        let mut p = Two { a: make(2), b: make(3) };
        p.a = v;
        v = p.b;
        step();
    }
    fn question(b: bool) -> Option<Two> {
        let w = make(2);
        let a = some(3)?;
        let b = some(if b { 1 } else { 4 })?;
        Some(Two { a, b })
    }
    pub fn due_question() {
        question(true);
        question(false);
    }

    // The value that waits, in a temporary.
    pub fn assign_call_behind() {
        let mut r = make(1);
        let x = &mut r;
        *x = make(2);
        step();
    }
    pub fn assign_in_statement() {
        let mut t = two();
        t.b = id(make(3));
        step();
    }

    // `|` with a guard: it runs for each alternative that fits, and its values are dropped each time.
    fn is(n: i32, wanted: i32) -> bool {
        let r = make(n);
        n == wanted
    }
    fn either(p: (i32, i32), wanted: i32) {
        match p {
            (x, _) | (_, x) if is(x, wanted) => gone(R(10)),
            _ => gone(R(20)),
        }
    }
    pub fn guard_twice() {
        either((1, 2), 1);
        either((1, 2), 2);
        either((1, 2), 3);
    }
    fn numbers(n: i32) {
        match n {
            4 | 5 if is(n, 5) => gone(R(10)),
            4 | 6 => gone(R(20)),
            _ => gone(R(30)),
        }
    }
    pub fn guard_apart() {
        numbers(4);
        numbers(5);
        numbers(6);
    }
    fn moved_after(t: (Option<R>, Option<R>), wanted: i32) {
        match t {
            (Some(x), _) | (_, Some(x)) if is(x.0, wanted) => {
                step();
                gone(x)
            }
            _ => step(),
        }
    }
    pub fn guard_then_move() {
        moved_after((Some(make(1)), Some(make(2))), 1);
        moved_after((Some(make(1)), Some(make(2))), 2);
        moved_after((None, Some(make(2))), 2);
        moved_after((Some(make(1)), Some(make(2))), 3);
    }
    fn within(p: (i32, i32), q: (i32, i32)) {
        match p {
            (x, _) | (_, x)
                if match q {
                    (y, _) | (_, y) if is(y, x) => {
                        let r = make(30);
                        is(y, 2)
                    }
                    _ => false,
                } =>
            {
                gone(R(10))
            }
            _ => gone(R(20)),
        }
    }
    pub fn guard_in_guard() {
        within((1, 2), (2, 1));
        within((3, 1), (1, 1));
    }
    fn product(t: (i32, i32, i32)) {
        match t {
            (x, _, 1 | 2) | (_, x, 2 | 3) if is(x, 9) => gone(R(10)),
            (4 | 5, x, _) | (x, 4 | 5, _) if is(x, 5) => gone(R(11)),
            _ => gone(R(20)),
        }
    }
    pub fn guard_choices() {
        product((4, 5, 2));
        product((5, 4, 3));
        product((9, 4, 1));
    }
    pub fn guard_with_loop() {
        let n = match (3, 4) {
            (x, _) | (_, x)
                if {
                    let r = make(x);
                    let mut again = true;
                    while again {
                        let s = make(7);
                        again = false;
                    }
                    let f = |y: i32| is(y, 4);
                    f(x)
                } =>
            {
                x
            }
            _ => 0,
        };
        gone(R(n));
    }

    // Two parts of one variable in a closure (`closure_parts` of branch `core-run`).
    fn parts_between(t: Two) -> Two {
        let f = || Two {
            a: t.a,
            b: {
                make(5);
                t.b
            },
        };
        f()
    }
    fn parts_some(t: Two, take: bool) -> Two {
        let f = || {
            if take {
                let z = t.a;
            }
            Two { a: t.b, b: make(7) }
        };
        f()
    }
    pub fn closure_parts() {
        parts_between(two());
        parts_some(two(), true);
        parts_some(two(), false);
    }

    // Only what is named as a constructor makes temporaries live longer.
    type Lent<'a> = Option<&'a R>;
    pub fn by_name() {
        let x = Some(&make(1));
        let y = std::option::Option::Some(&make(2));
        step();
    }
    pub fn by_type() {
        let x = <Option<_>>::Some(&make(1));
        step();
    }
    pub fn by_alias() {
        let x = Lent::Some(&make(1));
        step();
    }
}

fn main() {
    let all: &[(&str, fn())] = &[
        ("end", drops::end),
        ("two_ends", drops::two_ends),
        ("moved", drops::moved),
        ("part", drops::part),
        ("again", drops::again),
        ("operands", drops::operands),
        ("block", drops::block),
        ("assign_made", drops::assign_made),
        ("assign_moved", drops::assign_moved),
        ("assign_field", drops::assign_field),
        ("assign_behind", drops::assign_behind),
        ("once", drops::once),
        ("some_left", drops::some_left),
        ("alternatives_in_closure", drops::alternatives_in_closure),
        ("alternatives_second", drops::alternatives_second),
        ("alternatives_not_given", drops::alternatives_not_given),
        ("not_called", drops::not_called),
        ("copied", drops::copied),
        ("statement", drops::statement),
        ("extended", drops::extended),
        ("reborrowed", drops::reborrowed),
        ("reborrowed_some", drops::reborrowed_some),
        ("reborrowed_pair", drops::reborrowed_pair),
        ("reborrowed_field", drops::reborrowed_field),
        ("extended_in_branch", drops::extended_in_branch),
        ("extended_in_else", drops::extended_in_else),
        ("extended_behind_two", drops::extended_behind_two),
        ("field_of_one", drops::field_of_one),
        ("labeled", drops::labeled),
        ("labeled_some", drops::labeled_some),
        ("labeled_brackets", drops::labeled_brackets),
        ("matched", drops::matched),
        ("due_args", drops::due_args),
        ("due_assign", drops::due_assign),
        ("due_assign_flag", drops::due_assign_flag),
        ("due_assign_part", drops::due_assign_part),
        ("due_assign_ref", drops::due_assign_ref),
        ("due_base_rest", drops::due_base_rest),
        ("due_block_value", drops::due_block_value),
        ("due_branches", drops::due_branches),
        ("due_closure_given", drops::due_closure_given),
        ("due_closure_once", drops::due_closure_once),
        ("due_if_let", drops::due_if_let),
        ("due_let_temps", drops::due_let_temps),
        ("due_match_temps", drops::due_match_temps),
        ("due_ops_in_struct", drops::due_ops_in_struct),
        ("due_options", drops::due_options),
        ("due_parts", drops::due_parts),
        ("due_pattern_let", drops::due_pattern_let),
        ("due_returns", drops::due_returns),
        ("due_self_store", drops::due_self_store),
        ("due_question", drops::due_question),
        ("assign_call_behind", drops::assign_call_behind),
        ("assign_in_statement", drops::assign_in_statement),
        ("guard_twice", drops::guard_twice),
        ("guard_apart", drops::guard_apart),
        ("guard_then_move", drops::guard_then_move),
        ("guard_in_guard", drops::guard_in_guard),
        ("guard_choices", drops::guard_choices),
        ("guard_with_loop", drops::guard_with_loop),
        ("closure_parts", drops::closure_parts),
        ("by_name", drops::by_name),
        ("by_type", drops::by_type),
        ("by_alias", drops::by_alias),
    ];
    for (name, f) in all {
        let (said, steps) = values::told(*f, 0);
        println!("{name} 0: {said}");
        for at in 1..=steps {
            println!("{name} {at}: {}", values::told(*f, at).0)
        }
    }
}
