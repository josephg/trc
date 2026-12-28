// Functions that rustc takes or refuses: `//~ E0282` stands in each line where it has this error, and `make.sh` asks
// whether that is so. `verdicts.rs` in `src/` compares the reader with it. `//> E0282` stands where the reader has the
// error of the line marked `//~` in the same function, as long as finding rustc's place is work of the messages (step 8
// of `designs/CORE.md`).

// The way of a receiver ends at a type that is not known yet, though `P` has the method itself.
fn end_of_the_way() {
    let x = P::new(any()); //~ E0282
    let y = x.clone(); //> E0282
    let z: P<u8> = y;
}
fn the_way_is_known() {
    let x = P::new(1u8);
    let y = x.clone();
    let z: P<u8> = y;
}

fn fields_of_a_union() {
    let one = Two32 { a: 1, b: 2 }; //~ E0784
    let none = Two32 {}; //~ E0784
}

fn constants_in_patterns() {
    let n = match "a" {
        NAME => 1,
        _ => 2,
    };
    let m = match &5 {
        FIVE => 1, //~ E0308
        _ => 2,
    };
}
fn the_type_is_told_later() {
    let n: u32 = <_>::made();
}

// Subtypes: `G` is a function pointer for any lifetime, `S` one for `'static`, and `W<G>` a subtype of `W<S>`.
fn first_the_wrong_way() {
    let s: &X<S> = any();
    let r: &X<G> = s; //~ E0308
}
fn method_of_the_supertype() {
    let s: W<S> = any();
    let r: u32 = s.m();
}
fn arms_that_fit() {
    let (b, g, s): (bool, W<G>, W<S>) = any();
    let r = match b {
        true => s,
        false => g,
    };
    let q: W<S> = r;
}
fn arms_that_do_not() {
    let (b, g, s): (bool, W<G>, W<S>) = any();
    let r = match b {
        true => g,
        false => s, //~ E0308
    };
    let q: W<S> = r;
}
fn arms_that_are_pointers() {
    let (b, g, s): (bool, G, S) = any();
    let r = match b {
        true => g,
        false => s, //~ E0308
    };
    let q: S = r;
}
fn arguments_and_assignments() {
    let g: W<G> = any();
    let mut s: W<S> = any();
    s = W(any::<G>());
    takes(g);
}
fn argument_not_general() {
    let s: W<S> = any();
    takes_any(s); //~ E0308
}
// Two variables that are not known yet stay two: each becomes a type of its own.
fn open_ones_stay_two() {
    let x: Held<_> = any();
    let y = x;
    let a: (Held<W<G>>, Held<W<S>>) = any();
    let mut w = (x, y);
    w = a;
}
fn known_by_what_comes_later() {
    let mut x = any();
    let y = x;
    x = Text::new();
    y.len();
}
fn never_known() {
    let x = any(); //~ E0282
    let y = x;
}
