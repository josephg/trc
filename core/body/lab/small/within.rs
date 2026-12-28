// Functions about types that have themselves in them, once `Cut` of `names.rs` holds a value. The reader must come to an
// end with each, whatever it says: see `ends.rs` in `src/`.

fn drop_itself() {
    let x: Itself = any();
}
fn drop_each_other() {
    let x: (One, Two) = any();
}
fn drop_growing() {
    let x: Grows<u8> = any();
}
fn drop_growing_twice() {
    let x: Both<u8> = any();
}
fn moved_or_copied() {
    let x: Grows<u8> = any();
    let y = x;
    let z = x;
}
fn wanted_without_size() {
    let mut x: Grows<Grows<u8>> = any();
    x = any();
}
fn lives_for_ever() {
    let x = &END;
    let y = &Sum::End;
}
fn covered() {
    match any::<Sum>() {
        Sum::End => {}
    }
}
fn covered_growing_twice() {
    match any::<Both<u8>>() {
        Both(p, Cut(a), b) => {}
    }
}
fn by_the_solver() {
    shared(any::<Grows<u8>>());
    shared(any::<Both<u8>>());
    shared(any::<(One, Itself)>());
}
fn in_a_closure() {
    let x: Itself = any();
    let f = move || {
        let y = &x;
    };
    f();
}
